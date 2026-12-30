//! The lamp's network: Matter and the updates (ADR-0021) on the same Wi-Fi.
//!
//! `rs-matter-embassy` comes with a ready-made driver (`EmbassyWifi`), but it
//! keeps the network to itself: there is no way to open one more connection
//! for the updates. So this is our own driver, made of the same public
//! parts, which runs both side by side. When updating `rs-matter-embassy`,
//! compare it with its `wireless/wifi.rs` and `wireless/wifi/esp_wifi.rs`.

use core::pin::pin;

use embassy_futures::select::{Either4, select4};
use esp_hal::peripherals::{BT, WIFI};
use esp_radio::wifi::{ControllerConfig, Interface, PowerSaveMode, WifiController};
use rs_matter_embassy::ble::BtpGattContext;
use rs_matter_embassy::enet::net::StackResources;
use rs_matter_embassy::enet::{
    ENET_MIN_SOCKET_SET, EnetMatterUdpBuffers, EnetNetif, EnetStack, create_enet_stack,
};
use rs_matter_embassy::matter::crypto::Rng;
use rs_matter_embassy::matter::dm::clusters::gen_diag::InterfaceTypeEnum;
use rs_matter_embassy::matter::dm::networks::wireless::WifiNetworks;
use rs_matter_embassy::matter::error::Error;
use rs_matter_embassy::matter::transport::network::mdns::builtin::BuiltinMdns;
use rs_matter_embassy::stack::network::{StackNetwork, WifiStackNetwork};
use rs_matter_embassy::stack::wireless::{WifiCoexDriver, WifiCoexTask};
use rs_matter_embassy::wifi::esp::EspWifiController;
use rs_matter_embassy::wireless::EmbassyGatt;
use rs_matter_embassy::wireless::esp::EspGattPeripheral;
use static_cell::ConstStaticCell;

use crate::flash::Flash;
use crate::trial::Trial;
use crate::update::{Buffers, Updates};

/// What the Matter stack keeps for its network: the Wi-Fi networks it knows,
/// and the Bluetooth memory. Ours ([`Memory`]) lives next to it.
pub(super) struct LampNetwork;

impl StackNetwork for LampNetwork {
    type Store = WifiNetworks;
    type Context = EmbassyGatt<()>;
}

impl WifiStackNetwork for LampNetwork {}

/// Matter's connections, and one more for the updates.
const SOCKETS: usize = ENET_MIN_SOCKET_SET + 1;

/// The network's memory: too big for a task's stack.
struct Memory {
    resources: StackResources<SOCKETS>,
    matter_buffers: EnetMatterUdpBuffers,
    mdns: BuiltinMdns,
    update_buffers: Buffers,
}

static MEMORY: ConstStaticCell<Memory> = ConstStaticCell::new(Memory {
    resources: StackResources::new(),
    matter_buffers: EnetMatterUdpBuffers::new(),
    mdns: BuiltinMdns::new(),
    update_buffers: Buffers::EMPTY,
});

/// The Wi-Fi and Bluetooth radio, for Matter to run on.
pub(super) struct LampWifi<'a, R> {
    wifi: WIFI<'static>,
    bt: BT<'static>,
    rand: R,
    bluetooth: &'a BtpGattContext,
    updates: Updates<'a>,
    trial: (&'a Flash, Trial),
    memory: &'static mut Memory,
}

impl<'a, R> LampWifi<'a, R> {
    /// Call it only once: it takes the one and only [`MEMORY`].
    pub(super) fn new(
        wifi: WIFI<'static>,
        bt: BT<'static>,
        rand: R,
        bluetooth: &'a BtpGattContext,
        updates: Updates<'a>,
        trial: (&'a Flash, Trial),
    ) -> Self {
        Self {
            wifi,
            bt,
            rand,
            bluetooth,
            updates,
            trial,
            memory: MEMORY.take(),
        }
    }
}

/// "Coex": Wi-Fi and Bluetooth at the same time, for pairing.
impl<R: Rng + Copy> WifiCoexDriver for LampWifi<'_, R> {
    async fn run<T: WifiCoexTask>(&mut self, mut matter: T) -> Result<(), Error> {
        // The settings of `EspWifiRadio`, and why it has them:
        // - `sta_disconnected_pm`: saving power while not connected would
        //   silence Bluetooth, which pairing needs;
        // - power saving off and full power (80 = 20 dBm): otherwise the
        //   signal is too weak to find and join the network.
        let mut controller = WifiController::new(
            self.wifi.reborrow(),
            ControllerConfig::default().with_sta_disconnected_pm(false),
        )
        .expect("Wi-Fi");
        controller
            .set_power_saving(PowerSaveMode::None)
            .expect("Wi-Fi power saving");
        controller.set_max_tx_power(80).expect("Wi-Fi power");
        let controller = EspWifiController::new(controller);
        // `Some`: with a random Bluetooth address.
        let mut bluetooth =
            EspGattPeripheral::new(self.bt.reborrow(), Some(self.rand), self.bluetooth);

        let mut seed = [0; size_of::<u64>()];
        self.rand.fill_bytes(&mut seed);
        let (network, mut runner) = create_enet_stack(
            Interface::station(),
            u64::from_le_bytes(seed),
            &mut self.memory.resources,
        );
        let matter_network = EnetStack::new(network, &self.memory.matter_buffers);
        let netif = EnetNetif::new(network, InterfaceTypeEnum::WiFi);

        // Side by side: Matter, the network itself, the updates, and
        // the trial of a new program. Only
        // Matter ever stops.
        let matter = pin!(matter.run(
            &matter_network,
            &netif,
            &controller,
            &mut self.memory.mdns,
            &mut bluetooth,
        ));
        let updates = pin!(self.updates.run(network, &mut self.memory.update_buffers));
        let (flash, trial) = &mut self.trial;
        let trial = pin!(trial.run(flash, network));
        match select4(matter, runner.run(), updates, trial).await {
            Either4::First(result) => result,
        }
    }
}
