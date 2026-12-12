use bandtotp_core::{icons, sync::SyncReceiver, wire::Frame, Vault};
use canopus_abi::{CanopusContext, FS_CREATE, FS_TRUNC, FS_WRITE};
use canopus_runtime::fs::{self, File};

const STAGING: &str = "brand-upload.tmp";

pub(crate) struct Upload {
    tx: u32,
    index: u8,
    next: u8,
    file: Option<File>,
}

pub(crate) fn filename(path: &[u8; 43]) -> &str {
    core::str::from_utf8(&path[..42]).unwrap()
}

pub(crate) fn cached(context: *const CanopusContext, path: &[u8; 43]) -> bool {
    fs::stat(context, filename(path)).is_ok_and(|stat| {
        stat.is_dir == 0 && stat.size as usize == icons::HEADER.len() + icons::PIXELS
    })
}

pub(crate) fn prune(context: *const CanopusContext, previous: &[[u8; 43]], vault: &Vault) {
    let current = vault
        .iter()
        .map(|entry| icons::path(entry.issuer.as_str()))
        .collect::<heapless::Vec<_, { bandtotp_core::MAX_ENTRIES }>>();
    for path in previous.iter().filter(|path| !current.contains(path)) {
        let _ = fs::remove(context, filename(path));
    }
}

pub(crate) fn receive(
    context: *const CanopusContext,
    receiver: &SyncReceiver,
    upload: &mut Option<Upload>,
    (tx, index, part, pixels): (u32, u8, u8, &[u8]),
) -> (Frame, bool) {
    let Some(issuer) = receiver.listed_issuer(tx, index) else {
        return (icons::reply(tx, index, part, icons::FAILED), false);
    };
    let path = icons::path(issuer);
    let (status, published) = if cached(context, &path) {
        (icons::PRESENT, false)
    } else if part == 0 {
        if !upload
            .as_ref()
            .is_some_and(|active| active.tx == tx && active.index == index)
        {
            *upload = Some(Upload {
                tx,
                index,
                next: 1,
                file: None,
            });
        }
        (icons::MISSING, false)
    } else if let Some(active) = upload
        .as_mut()
        .filter(|active| active.tx == tx && active.index == index)
    {
        if part + 1 == active.next {
            (icons::MISSING, false)
        } else if part != active.next {
            (icons::FAILED, false)
        } else if active
            .save_chunk(context, filename(&path), part, pixels)
            .is_err()
        {
            *upload = None;
            let _ = fs::remove(context, STAGING);
            (icons::FAILED, false)
        } else if part == icons::LAST {
            *upload = None;
            if cached(context, &path) {
                (icons::PRESENT, true)
            } else {
                (icons::FAILED, false)
            }
        } else {
            active.next += 1;
            (icons::MISSING, false)
        }
    } else {
        (icons::FAILED, false)
    };
    (icons::reply(tx, index, part, status), published)
}

impl Upload {
    fn save_chunk(
        &mut self,
        context: *const CanopusContext,
        path: &str,
        part: u8,
        pixels: &[u8],
    ) -> Result<(), i32> {
        if part == 1 {
            let mut file = File::open(context, STAGING, FS_WRITE | FS_CREATE | FS_TRUNC)?;
            crate::storage::write_all(&mut file, &icons::HEADER)?;
            self.file = Some(file);
        }
        let file = self.file.as_mut().ok_or(-22)?;
        crate::storage::write_all(file, pixels)?;
        if part == icons::LAST {
            file.sync()?;
            drop(self.file.take());
            fs::rename(context, STAGING, path)?;
        }
        Ok(())
    }
}
