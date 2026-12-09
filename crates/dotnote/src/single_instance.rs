//! One Dotnote at a time on Windows and Linux: opening a note from Explorer /
//! the file manager while Dotnote runs opens it in the running window, instead
//! of starting a second app. (macOS does this itself, see `platform.rs`.)
//!
//! The message format is in `dotnote_core::instance`. Here is the plumbing: a
//! localhost socket read by a plain thread, whose paths go down the same
//! channel as Finder's (`open_paths.rs`).

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use dotnote_core::instance::{self, ACK};
use dotnote_core::settings::Settings;
use futures::channel::mpsc::UnboundedSender;

use crate::platform;

/// How long to wait for the running app. It answers at once when it's there.
const TIMEOUT: Duration = Duration::from_secs(2);
/// A hand-off message is a few paths; refuse anything far bigger.
const MAX_MESSAGE: u64 = 256 * 1024;

/// Sends `paths` to a running Dotnote. `true` means it has them, and this
/// launch should quit without opening a window.
pub fn hand_off(paths: &[PathBuf]) -> bool {
    if !platform::hands_off_to_running_app() {
        return false;
    }
    let Some(port) = port_file()
        .and_then(|file| fs::read_to_string(file).ok())
        .and_then(|text| instance::parse_port(&text))
    else {
        return false; // no Dotnote has run yet
    };
    match send(port, paths) {
        Ok(()) => true,
        Err(error) => {
            // Usually a port file left by a Dotnote that has quit.
            log::info!("no running Dotnote on port {port}: {error}");
            false
        }
    }
}

fn send(port: u16, paths: &[PathBuf]) -> io::Result<()> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(instance::encode(paths).as_bytes())?;
    stream.shutdown(Shutdown::Write)?; // tells the other side the message is complete
    let mut answer = String::new();
    stream.take(64).read_to_string(&mut answer)?;
    if answer.trim() == ACK {
        Ok(())
    } else {
        Err(io::Error::other("another program answered"))
    }
}

/// Listens for later launches; their paths are sent to `requests`. Failing to
/// listen only means later launches open their own window, so it's logged.
pub fn listen(requests: UnboundedSender<Vec<PathBuf>>) {
    if !platform::hands_off_to_running_app() {
        return;
    }
    if let Err(error) = start_listening(requests) {
        log::warn!("can't receive notes from later launches: {error}");
    }
}

fn start_listening(requests: UnboundedSender<Vec<PathBuf>>) -> io::Result<()> {
    let file = port_file().ok_or_else(|| io::Error::other("no config folder"))?;
    // Port 0: the OS picks a free one.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    dotnote_core::fs_ops::atomic_write(&file, port.to_string().as_bytes())
        .map_err(io::Error::other)?;

    // A plain thread: `accept` blocks, which GPUI's executors must never do.
    std::thread::Builder::new()
        .name("dotnote-instance".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let result = stream.and_then(|stream| receive(stream, &requests));
                if let Err(error) = result {
                    log::warn!("a later launch couldn't hand over its notes: {error}");
                }
                if requests.is_closed() {
                    break; // the app is quitting
                }
            }
        })?;
    Ok(())
}

fn receive(mut stream: TcpStream, requests: &UnboundedSender<Vec<PathBuf>>) -> io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut message = String::new();
    (&mut stream)
        .take(MAX_MESSAGE)
        .read_to_string(&mut message)?;
    let Some(paths) = instance::decode(&message) else {
        return Ok(()); // not a Dotnote launch: ignore it
    };
    requests.unbounded_send(paths).map_err(io::Error::other)?;
    stream.write_all(ACK.as_bytes())
}

/// `instance.port` next to `settings.json`.
fn port_file() -> Option<PathBuf> {
    instance::port_file(&Settings::default_path()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::channel::mpsc::unbounded;

    #[test]
    fn a_later_launch_hands_its_paths_to_the_running_app() {
        let (requests, mut received) = unbounded();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let running = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            receive(stream, &requests).unwrap();
        });

        let paths = vec![PathBuf::from("/notes/日記 📝.md")];
        send(port, &paths).unwrap();
        running.join().unwrap();
        assert_eq!(received.try_recv().unwrap(), paths);
    }

    #[test]
    fn another_program_on_the_port_is_not_a_hand_off() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let other = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut ignored = String::new();
            let _ = stream.read_to_string(&mut ignored);
            stream.write_all(b"HTTP/1.1 400 Bad Request\r\n").unwrap();
        });

        assert!(send(port, &[]).is_err());
        other.join().unwrap();
    }
}
