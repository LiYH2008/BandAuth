# Aeris UI Vendor Notes

- Upstream: https://github.com/ClaralightDesign/Aeris-UI
- Revision: `749f67e5ffe85a80fcc1b67872469bfac38acfcd`
- License: AGPL-3.0-only; see `LICENSE`.
- Local change: `band-11` selects Band 11 UI code without selecting a firmware backend. BandTOTP selects the exact Canopus firmware backend from its Cargo target feature. Preserve this separation when updating upstream files.
- Local change: Cargo loads the Canopus dependency from the [vendored SDK](../canopus/UPSTREAM.md).
- Local change: Use LVGL 9's radius property (12) consistently on device and in DevBox. Position scaled images using the image widget's center pivot rather than the object's style pivot; capsule slices overlap their clip edges to avoid seams.
- Local change: Strip the Band 11 firmware theme from Aeris backgrounds, capsules and scrolling surfaces before applying layout styles. This matches DevBox's unstyled containers and keeps viewport-relative coordinates free of inherited padding.
