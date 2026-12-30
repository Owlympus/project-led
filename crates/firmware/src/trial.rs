//! The trial of a new program received over Wi-Fi (ADR-0021): if it crashes,
//! freezes or never joins the network, the lamp goes back to the previous
//! one by itself. The rules are in `ota` (`trial.rs`), testable on the
//! computer.

use embassy_time::{Duration, Instant, Timer};
use esp_hal::peripherals::RTC_TIMER;
use esp_hal::rtc_cntl::{Rtc, Rwdt, RwdtStage, RwdtStageAction};
use esp_hal::system::software_reset;
use log::{error, info, warn};
use ota::Startup;
use rs_matter_embassy::enet::net::Stack;

use crate::flash::Flash;

/// How long a new program may take to pass. Joining the Wi-Fi takes some
/// 10 s, then it must stay there 20 s.
const TIME_LIMIT_S: u64 = 120;

/// How often to look at the network.
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// The trial under way, if there is one.
pub struct Trial {
    under_way: Option<UnderWay>,
}

struct UnderWay {
    progress: ota::Trial,
    /// The chip's watchdog, a timer independent from the program: it restarts
    /// the chip unless we stop it in time, even if the program is frozen.
    watchdog: Rwdt,
}

/// Looks at how the last start went. Call it as early as possible: a crash
/// before this cannot be repaired without a cable.
pub fn begin(flash: &Flash, rtc: RTC_TIMER<'static>) -> Trial {
    let startup = Startup::from_mark(flash.mark());
    match startup {
        Startup::Normal => return Trial { under_way: None },
        Startup::GoBack => {
            error!("Trial: this program failed, going back to the previous one");
            match flash.reject() {
                Ok(()) => software_reset(),
                // Better a lamp on trial than one that restarts forever.
                Err(err) => error!("Trial: cannot go back ({err:?})"),
            }
            return Trial { under_way: None };
        }
        Startup::BeginTrial => {}
    }

    warn!("Trial: first start of a new program, {TIME_LIMIT_S} s to join the network");
    if let Err(err) = flash.mark_on_trial() {
        // Without the mark, a restart would only begin the trial again.
        error!("Trial: cannot mark the program ({err:?})");
    }
    let mut watchdog = Rtc::new(rtc).rwdt;
    watchdog.set_timeout(
        RwdtStage::Stage0,
        esp_hal::time::Duration::from_secs(TIME_LIMIT_S),
    );
    watchdog.set_stage_action(RwdtStage::Stage0, RwdtStageAction::ResetSystem);
    watchdog.enable();
    Trial {
        under_way: Some(UnderWay {
            progress: ota::Trial::default(),
            watchdog,
        }),
    }
}

impl Trial {
    /// Keeps the new program once it passes. Never returns.
    pub async fn run(&mut self, flash: &Flash, network: Stack<'_>) -> ! {
        while let Some(trial) = &mut self.under_way {
            Timer::after(CHECK_EVERY).await;
            // An IPv4 address: what the computer uses to find the lamp.
            let reachable = network.is_link_up() && network.config_v4().is_some();
            #[cfg(feature = "crash-test")]
            if reachable {
                // Time for the computer to see this version run.
                Timer::after(Duration::from_secs(5)).await;
                panic!("crash test: the lamp must go back to the previous program");
            }
            if !trial.progress.check(Instant::now().as_millis(), reachable) {
                continue;
            }
            match flash.keep() {
                Ok(()) => info!("Trial: passed, keeping this program"),
                Err(err) => error!("Trial: passed, but cannot be saved ({err:?})"),
            }
            trial.watchdog.disable();
            self.under_way = None;
        }
        core::future::pending::<()>().await;
        unreachable!("`pending` never ends");
    }
}
