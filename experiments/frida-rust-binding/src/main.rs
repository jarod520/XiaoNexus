use frida::{DeviceManager, Frida, Message, ScriptHandler, ScriptOption};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

struct Fixture(Child);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Handler(Sender<String>);
impl ScriptHandler for Handler {
    fn on_message(&mut self, message: &Message, _: Option<Vec<u8>>) {
        if let Message::Other(payload) = message {
            if let Some(raw) = payload.get("data").and_then(|v| v.as_str()) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
                    if let Some(text) = value["payload"]["probe"].as_str() {
                        let _ = self.0.send(text.to_owned());
                    }
                }
            }
        }
    }
}

fn check() -> Result<(), Box<dyn std::error::Error>> {
    let ui = unsafe { Frida::obtain() };
    assert_eq!(Frida::version(), "16.6.6");
    let manager = DeviceManager::obtain(&ui);
    let device = manager.get_local_device()?;
    assert_eq!(device.get_id(), "local");
    println!("CORE_16_6_6_LOCAL_OK");
    let mut fixture = Fixture(
        Command::new(std::env::current_exe()?)
            .arg("--fixture")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(fixture.0.try_wait()?.is_none());
    // The only attach target is the fixture created by this process.
    let session = device.attach(fixture.0.id())?;
    println!("FIXTURE_ATTACHED");
    let mut options = ScriptOption::new();
    let mut script = session.create_script(
        r#"recv('verify', message => send({probe: message.payload}));
           send({probe: 'ready'});"#,
        &mut options,
    )?;
    let (tx, rx) = mpsc::channel();
    script.handle_message(Handler(tx))?;
    script.load()?;
    assert_eq!(rx.recv_timeout(Duration::from_secs(4))?, "ready");
    println!("JS_READY_RECEIVED");
    script.post(r#"{"type":"verify","payload":"round-trip"}"#, None)?;
    assert_eq!(rx.recv_timeout(Duration::from_secs(4))?, "round-trip");
    script.unload()?;
    drop(script);
    session.detach()?;
    assert!(session.is_detached());
    assert!(fixture.0.try_wait()?.is_none());
    println!("JAVASCRIPT_ROUND_TRIP_AND_CLEAN_DETACH_OK");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--fixture") {
        std::thread::sleep(Duration::from_secs(25));
        return Ok(());
    }
    check()
}
