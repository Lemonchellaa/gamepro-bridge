//! Нажимает Guide на виртуальном Xbox 360: открывает или закрывает игровую панель Windows.
use std::time::Duration;
use stickmorph::{
    usbip::VirtualPad,
    xpad::{btn, XState},
};

fn main() -> anyhow::Result<()> {
    let pad = VirtualPad::plug(Default::default())?;
    let sleep = |ms| std::thread::sleep(Duration::from_millis(ms));
    sleep(2500);
    pad.update(&XState { buttons: btn::GUIDE, ..Default::default() });
    sleep(120);
    pad.update(&XState::default());
    sleep(1500);
    Ok(())
}
