//! Copying a secret clears the clipboard after 60 seconds, unless the user copied
//! something else meanwhile (NFR-SECURITY 2.4).

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kuducash_desktop::clipboard::{Clipboard, SecretClipboard, Sleeper};
use zeroize::Zeroizing;

#[derive(Default)]
struct FakeClipboard {
    text: Mutex<Option<String>>,
}

impl Clipboard for FakeClipboard {
    fn read(&self) -> Option<Zeroizing<String>> {
        self.text.lock().unwrap().clone().map(Zeroizing::new)
    }
    fn write(&self, text: &str) -> bool {
        *self.text.lock().unwrap() = Some(text.to_owned());
        true
    }
    fn clear(&self) {
        *self.text.lock().unwrap() = None;
    }
}

/// Sleeps until the test says the time has passed.
struct FakeSleeper {
    slept: Mutex<Vec<Duration>>,
    wake: Mutex<Receiver<()>>,
}

fn sleeper() -> (Arc<FakeSleeper>, Sender<()>) {
    let (tx, rx) = channel();
    let s = Arc::new(FakeSleeper {
        slept: Mutex::new(Vec::new()),
        wake: Mutex::new(rx),
    });
    (s, tx)
}

impl Sleeper for FakeSleeper {
    fn sleep(&self, d: Duration) {
        self.slept.lock().unwrap().push(d);
        let _ = self.wake.lock().unwrap().recv();
    }
}

#[test]
fn nfr_security_ac6_clipboard_cleared_after_60s_if_unchanged() {
    let board = Arc::new(FakeClipboard::default());
    let (sleep, wake) = sleeper();
    let clip = SecretClipboard::new(board.clone(), sleep.clone());
    let timer = clip.copy("ABCD-EFGH").unwrap();
    assert_eq!(board.read().unwrap().as_str(), "ABCD-EFGH");
    wake.send(()).unwrap();
    timer.join().unwrap();
    assert_eq!(*sleep.slept.lock().unwrap(), vec![Duration::from_secs(60)]);
    assert!(board.read().is_none(), "cleared");
}

#[test]
fn nfr_security_ac6_clipboard_left_alone_if_user_copied_else() {
    let board = Arc::new(FakeClipboard::default());
    let (sleep, wake) = sleeper();
    let clip = SecretClipboard::new(board.clone(), sleep);
    let timer = clip.copy("ABCD-EFGH").unwrap();
    board.write("a shopping list");
    wake.send(()).unwrap();
    timer.join().unwrap();
    assert_eq!(board.read().unwrap().as_str(), "a shopping list");
}

#[test]
fn copy_failure_is_reported() {
    struct Broken;
    impl Clipboard for Broken {
        fn read(&self) -> Option<Zeroizing<String>> {
            None
        }
        fn write(&self, _: &str) -> bool {
            false
        }
        fn clear(&self) {}
    }
    let (sleep, _wake) = sleeper();
    let clip = SecretClipboard::new(Arc::new(Broken), sleep);
    assert_eq!(clip.copy("x").unwrap_err().code, "clipboard.failed");
}
