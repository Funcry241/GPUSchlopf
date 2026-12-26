// A bounded, non-blocking notification queue. No rendering or pipe writes on the service thread.
use super::*;
use std::sync::{atomic::AtomicUsize, Mutex, OnceLock};
use std::time::Instant;
static CHANGED: OnceLock<mpsc::SyncSender<()>> = OnceLock::new();
static ORPHAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static REPLIES: AtomicUsize = AtomicUsize::new(0);
static CARDS: Mutex<Option<(Instant, Vec<Card>)>> = Mutex::new(None);
pub(super) struct Reply;
impl Reply {
    pub fn begin() -> Self {
        REPLIES.fetch_add(1, SeqCst);
        Self
    }
}
impl Drop for Reply {
    fn drop(&mut self) {
        if REPLIES.fetch_sub(1, SeqCst) == 1 && ORPHAN.load(SeqCst) {
            changed();
        }
    }
}
pub(super) fn changed() {
    if let Some(tx) = CHANGED.get() {
        let _ = tx.try_send(());
    }
}
pub(super) fn sample(cards: &[Card]) {
    if CHANGED.get().is_none() {
        return;
    }
    let mut store = CARDS.lock().unwrap();
    let (at, list) = store.get_or_insert_with(|| (Instant::now(), Vec::with_capacity(10)));
    *at = Instant::now();
    list.clear();
    list.extend_from_slice(cards);
}
pub(crate) fn stop(c: &mut Core, replies: usize) -> bool {
    if c.failed || !c.pending.is_empty() || c.book.tray_busy() || replies != 0 {
        return false;
    }
    // No other caller can receive a new grant between the idle check and exit.
    c.failed = true;
    true
}
fn report(core: &Shared) -> Option<String> {
    let c = core.lock().ok()?;
    let (at, cards) = CARDS.lock().ok()?.as_ref()?.clone();
    Some(format_view(&c, &cards, at.elapsed().as_millis()))
}
pub(crate) fn format_view(c: &Core, cards: &[Card], age: u128) -> String {
    let state = if c.failed {
        4
    } else {
        c.book.tray_state(cards)
    };

    let mut s = format!("S{state} {age}");
    if cards.is_empty() {
        s.push_str("|Keine GPU-Messwerte verfügbar");
    }
    for card in cards {
        let temp = card.temp.map_or_else(|| "–".into(), |x| x.to_string());
        let mem = if card.total > 0 && card.free <= card.total {
            format!("{} / {} MiB", card.total - card.free, card.total)
        } else {
            "–".into()
        };
        s.push_str(&format!("|{temp} °C · {mem} · PCI {:08X}", card.bus));
    }
    s
}
fn line(s: &str) -> bool {
    let mut o = io::stdout().lock();
    writeln!(o, "{s}").and_then(|_| o.flush()).is_ok()
}
pub(super) fn attach(core: &Shared) {
    let (tx, rx) = mpsc::sync_channel(1);
    if CHANGED.set(tx).is_err() {
        return;
    }
    let state = core.clone();
    sample(&state.lock().unwrap().cards);
    thread::spawn(move || {
        while rx.recv().is_ok() {
            if ORPHAN.load(SeqCst) {
                if let Ok(mut c) = state.lock() {
                    if stop(&mut c, REPLIES.load(SeqCst)) {
                        std::process::exit(0);
                    }
                }
                continue;
            }
            let Some(s) = report(&state) else {
                line("EInterner Dienstfehler");
                break;
            };
            if !line(&s) {
                ORPHAN.store(true, SeqCst);
                changed();
            }
        }
    });
    changed();
    let state = core.clone();
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        let mut buf = [0u8; 1];
        let mut status = None;
        while input.read_exact(&mut buf).is_ok() {
            match buf[0] {
                b'Q' => {
                    if let Ok(mut c) = state.lock() {
                        if stop(&mut c, REPLIES.load(SeqCst)) {
                            std::process::exit(0);
                        }
                    }
                    line("B");
                    changed();
                }
                b'R' => {
                    let mut read = || -> io::Result<()> {
                        if status.is_none() {
                            status = Some(tentakel::Statusleitung::verbinden(&home()?)?);
                        }
                        status.as_mut().unwrap().status_v1(1, None)?;
                        Ok(())
                    };
                    if let Err(e) = (read)() {
                        status = None;
                        line(&format!("F{e}"));
                    } else {
                        if let Some(s) = report(&state) {
                            line(&format!("A{}", &s[1..]));
                        }
                    }
                }
                _ => {}
            }
        }
        ORPHAN.store(true, SeqCst);
        changed();
    });
}
