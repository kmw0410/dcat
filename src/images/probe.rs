use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::fd::{AsRawFd, RawFd},
    sync::OnceLock,
    time::{Duration, Instant},
};

const QUERY: &[u8] = b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c";
const TIMEOUT: Duration = Duration::from_millis(120);

pub(super) fn supports_kitty() -> bool {
    static RESULT: OnceLock<bool> = OnceLock::new();
    *RESULT.get_or_init(probe)
}

struct TerminalMode {
    fd: RawFd,
    original: libc::termios,
}

impl TerminalMode {
    fn enter(fd: RawFd) -> Option<Self> {
        let mut original = std::mem::MaybeUninit::<libc::termios>::uninit();
        if unsafe { libc::tcgetattr(fd, original.as_mut_ptr()) } != 0 {
            return None;
        }
        let original = unsafe { original.assume_init() };
        let mut raw = original;
        raw.c_lflag &= !(libc::ICANON | libc::ECHO);
        raw.c_cc[libc::VMIN] = 0;
        raw.c_cc[libc::VTIME] = 0;
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
            return None;
        }
        Some(Self { fd, original })
    }
}

impl Drop for TerminalMode {
    fn drop(&mut self) {
        unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.original) };
    }
}

fn probe() -> bool {
    let Ok(mut tty) = OpenOptions::new().read(true).write(true).open("/dev/tty") else {
        return false;
    };
    probe_on(&mut tty)
}

fn probe_on(tty: &mut File) -> bool {
    let Some(_mode) = TerminalMode::enter(tty.as_raw_fd()) else {
        return false;
    };
    if tty.write_all(QUERY).and_then(|_| tty.flush()).is_err() {
        return false;
    }
    let deadline = Instant::now() + TIMEOUT;
    let mut response = Vec::new();
    let mut chunk = [0u8; 256];
    while response.len() < 4096 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let mut pollfd = libc::pollfd {
            fd: tty.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout = remaining.as_millis().min(i32::MAX as u128) as i32;
        if unsafe { libc::poll(&mut pollfd, 1, timeout) } <= 0 {
            break;
        }
        match tty.read(&mut chunk) {
            Ok(0) => continue,
            Ok(n) => response.extend_from_slice(&chunk[..n]),
            Err(_) => break,
        }
        if let Some(supported) = response_status(&response) {
            return supported;
        }
    }
    false
}

fn response_status(response: &[u8]) -> Option<bool> {
    let response = String::from_utf8_lossy(response);
    if let Some(start) = response.find("\x1b_Gi=31;") {
        let payload = &response[start + "\x1b_Gi=31;".len()..];
        if let Some(end) = payload.find("\x1b\\") {
            return Some(&payload[..end] == "OK");
        }
    }
    if let Some(start) = response.find("\x1b[?") {
        if response[start + 3..].contains('c') {
            return Some(false);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kitty_reply_precedes_device_attributes() {
        assert_eq!(
            response_status(b"\x1b_Gi=31;OK\x1b\\\x1b[?1;2c"),
            Some(true)
        );
        assert_eq!(response_status(b"\x1b[?1;2c"), Some(false));
        assert_eq!(response_status(b"\x1b_Gi=31;EINVAL\x1b\\"), Some(false));
        assert_eq!(response_status(b"\x1b_Gi=31;O"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn probe_reads_terminal_reply_and_restores_mode() {
        use std::os::fd::FromRawFd;
        for (reply, expected) in [
            (&b"\x1b_Gi=31;OK\x1b\\\x1b[?1;2c"[..], true),
            (&b"\x1b[?1;2c"[..], false),
        ] {
            let mut master_fd = -1;
            let mut slave_fd = -1;
            assert_eq!(
                unsafe {
                    libc::openpty(
                        &mut master_fd,
                        &mut slave_fd,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                },
                0
            );
            let mut master = unsafe { File::from_raw_fd(master_fd) };
            let mut slave = unsafe { File::from_raw_fd(slave_fd) };
            let mut before = std::mem::MaybeUninit::<libc::termios>::uninit();
            assert_eq!(unsafe { libc::tcgetattr(slave_fd, before.as_mut_ptr()) }, 0);
            let before = unsafe { before.assume_init() };
            let (release, hold) = std::sync::mpsc::channel();
            let responder = std::thread::spawn(move || {
                let mut query = vec![0u8; QUERY.len()];
                master.read_exact(&mut query).unwrap();
                assert_eq!(query, QUERY);
                master.write_all(reply).unwrap();
                hold.recv().unwrap();
            });
            assert_eq!(probe_on(&mut slave), expected);
            let mut after = std::mem::MaybeUninit::<libc::termios>::uninit();
            assert_eq!(unsafe { libc::tcgetattr(slave_fd, after.as_mut_ptr()) }, 0);
            let after = unsafe { after.assume_init() };
            assert_eq!(before.c_lflag, after.c_lflag);
            assert_eq!(before.c_cc[libc::VMIN], after.c_cc[libc::VMIN]);
            assert_eq!(before.c_cc[libc::VTIME], after.c_cc[libc::VTIME]);
            release.send(()).unwrap();
            responder.join().unwrap();
        }
    }
}
