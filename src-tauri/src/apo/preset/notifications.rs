use super::*;
use std::{
    sync::mpsc::{self, Sender},
    thread,
};
use windows::{
    core::{implement, Result as WinResult, PCWSTR},
    Win32::{Foundation::PROPERTYKEY, Media::Audio::*},
};

enum Message {
    Change(String),
    Stop,
}

#[implement(IMMNotificationClient)]
struct Events(Sender<Message>);
impl Events {
    fn post(&self, id: &PCWSTR) {
        // Windows owns the pointer for the duration of the callback only.
        // Do not call the audio engine, block or touch config files here.
        if let Ok(id) = unsafe { id.to_string() } {
            if guid(&id).is_some() {
                let _ = self.0.send(Message::Change(id));
            }
        }
    }
}
impl IMMNotificationClient_Impl for Events_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, _: DEVICE_STATE) -> WinResult<()> {
        self.post(id);
        Ok(())
    }
    fn OnDeviceAdded(&self, id: &PCWSTR) -> WinResult<()> {
        self.post(id);
        Ok(())
    }
    fn OnDeviceRemoved(&self, id: &PCWSTR) -> WinResult<()> {
        self.post(id);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> WinResult<()> {
        Ok(())
    }
}

pub struct Monitor {
    sender: Sender<Message>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Monitor {
    pub fn start() -> Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let events = Events(sender.clone());
        let (ready, started) = mpsc::sync_channel(1);
        let handle = thread::Builder::new()
            .name("Spark connection events".into())
            .spawn(move || {
                let init = || -> Result<_> {
                    let com = devices::Apartment::open()?;
                    let enumerator = devices::enumerator()?;
                    let sink: IMMNotificationClient = events.into();
                    unsafe {
                        enumerator.RegisterEndpointNotificationCallback(&sink)?;
                    }
                    Ok((com, enumerator, sink))
                };
                let (_com, enumerator, sink) = match init() {
                    Ok(data) => data,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                let _ = ready.send(Ok(()));
                while let Ok(Message::Change(id)) = receiver.recv() {
                    if let Err(e) = restore_default(Some(&id)) {
                        eprintln!("Could not restore Spark preset: {e:#}");
                    }
                }
                unsafe {
                    let _ = enumerator.UnregisterEndpointNotificationCallback(&sink);
                }
            })?;
        started.recv()??;
        Ok(Self {
            sender,
            handle: Some(handle),
        })
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Registers and releases a Windows audio endpoint notification callback"]
    fn notification_registration() {
        drop(Monitor::start().unwrap());
    }
}
