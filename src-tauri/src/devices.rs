// Windows ADB builds may omit the usb: field even for physical devices.
pub struct Device<'a> {
    pub serial: &'a str,
    pub state: &'a str,
}
pub fn usb_list(list: &str) -> Vec<Device<'_>> {
    list.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let serial = fields.next()?;
            let state = fields.next()?;
            if !matches!(
                state,
                "device"
                    | "unauthorized"
                    | "offline"
                    | "authorizing"
                    | "connecting"
                    | "recovery"
                    | "sideload"
                    | "bootloader"
            ) {
                return None;
            }
            let explicit_usb = fields.any(|f| f.starts_with("usb:"));
            if !explicit_usb
                && (serial.contains(':')
                    || serial.starts_with("emulator-")
                    || serial.contains("._adb")
                    || serial.starts_with("adb-") && serial.contains("-tls-"))
            {
                return None;
            }
            Some(Device { serial, state })
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_usb_without_path_and_other_transports() {
        let rows=usb_list("List of devices attached\r\nR58XYZ device product:a15 model:SM_A155F transport_id:2\r\n127.0.0.1:5555 device\nemulator-5554 device\nadb-xyz._adb-tls-connect._tcp device\n");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].serial, "R58XYZ");
    }
    #[test]
    fn offline_or_untrusted_is_visible() {
        let rows = usb_list("R1 unauthorized\r\nR2 offline\r\n");
        assert_eq!(rows[0].state, "unauthorized");
        assert_eq!(rows[1].state, "offline");
        assert!(usb_list("List of devices attached\r\n\r\n").is_empty());
    }
}
