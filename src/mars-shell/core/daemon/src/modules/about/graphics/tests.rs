use std::env;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process;

use super::*;

const PCI_IDS: &str = "8086  Intel Corporation\n\
    \t64a0  Core Ultra 200V Series Processors Arc Graphics 130V/140V GPU\n\
    1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\
    \t15bf  Phoenix1\n\
    10de  NVIDIA Corporation\n\
    \t28e0  AD107M [GeForce RTX 4060 Max-Q / Mobile]\n";
const AMD_IDS: &str = "# List of AMDGPU IDs\n1.0.0\n\
    15BF,\tC4,\tAMD Radeon 780M Graphics\n15BF,\tC5,\tAMD Radeon 740M Graphics\n";

struct Machine(PathBuf);

impl Machine {
    fn new(test: &str) -> Machine {
        let root = env::temp_dir().join(format!("about-graphics-{test}-{}", process::id()));
        let machine = Machine(root);
        machine.write("usr/share/hwdata/pci.ids", PCI_IDS);
        machine.write(AMD_NAMES, AMD_IDS);
        machine
    }

    fn write(&self, file: &str, text: &str) {
        let file = self.0.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn card(&self, number: u32, slot: &str, [vendor, device, revision]: [&str; 3]) {
        let folder = format!("sys/devices/{slot}");
        self.write(&format!("{folder}/vendor"), vendor);
        self.write(&format!("{folder}/device"), device);
        self.write(&format!("{folder}/revision"), revision);
        let card = self.0.join(format!("sys/class/drm/card{number}"));
        fs::create_dir_all(&card).unwrap();
        symlink(self.0.join(folder), card.join("device")).unwrap();
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn graphics(name: &str, maker: &'static str, built_in: bool) -> Graphics {
    Graphics {
        name: name.to_string(),
        maker: Some(maker),
        built_in,
    }
}

#[test]
fn the_chip_in_the_processor_comes_before_the_second_one() {
    let machine = Machine::new("hybrid");
    machine.card(0, "0000:01:00.0", ["0x10de\n", "0x28e0\n", "0xa1\n"]);
    machine.card(1, INTEL_BUILT_IN_SLOT, ["0x8086\n", "0x64a0\n", "0x04\n"]);
    assert_eq!(
        read(&machine.0),
        [
            graphics("Arc 130V / 140V", "Intel", true),
            graphics("GeForce RTX 4060", "NVIDIA", false),
        ]
    );
}

#[test]
fn amd_chips_are_told_apart_by_their_revision() {
    let machine = Machine::new("amd");
    machine.card(0, "0000:c1:00.0", ["0x1002\n", "0x15bf\n", "0xc4\n"]);
    machine.write("sys/devices/0000:c1:00.0/hwmon/hwmon3/in1_input", "700\n");
    machine.card(1, "0000:03:00.0", ["0x1002\n", "0x15bf\n", "0xff\n"]);
    assert_eq!(
        read(&machine.0),
        [
            graphics("Radeon 780M", "AMD", true),
            graphics("Phoenix1", "AMD", false),
        ]
    );
}

#[test]
fn a_chip_the_lists_do_not_know_is_named_by_its_maker_or_not_at_all() {
    let machine = Machine::new("unlisted");
    machine.card(0, "0000:01:00.0", ["0x10de\n", "0xffff\n", "0xa1\n"]);
    machine.card(1, "0000:02:00.0", ["0x1af4\n", "0x1050\n", "0x01\n"]);
    assert_eq!(
        read(&machine.0),
        [graphics("NVIDIA graphics", "NVIDIA", false)]
    );
}

#[test]
fn a_listed_name_becomes_the_one_on_the_box() {
    for (maker, listed, shown) in [
        (
            Maker::Intel,
            "TigerLake-LP GT2 [Iris Xe Graphics]",
            "Iris Xe Graphics",
        ),
        (
            Maker::Intel,
            "Raptor Lake-P [Intel Graphics]",
            "Intel Graphics",
        ),
        (
            Maker::Intel,
            "Meteor Lake-P [Intel Arc Graphics]",
            "Arc Graphics",
        ),
        (Maker::Intel, "Comet Lake UHD Graphics", "UHD Graphics"),
        (Maker::Intel, "DG2 [Arc A380]", "Arc A380"),
        (
            Maker::Intel,
            "Crystal Well Integrated Iris Pro Graphics 5200",
            "Iris Pro Graphics 5200",
        ),
        (
            Maker::Intel,
            "Mobile GM965/GL960 Integrated Graphics Controller (primary)",
            "Integrated Graphics",
        ),
        (Maker::Amd, "Raphael [Radeon 610M]", "Radeon 610M"),
        (Maker::Amd, "AMD Radeon RX 7800 XT", "Radeon RX 7800 XT"),
        (Maker::Amd, "AMD Radeon Graphics", "Radeon Graphics"),
        (
            Maker::Amd,
            "Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE]",
            "Radeon RX 7900 XT / 7900 XTX / 7900 GRE",
        ),
        (
            Maker::Nvidia,
            "TU117M [GeForce GTX 1650 Mobile / Max-Q]",
            "GeForce GTX 1650",
        ),
        (
            Maker::Nvidia,
            "AD102 [GeForce RTX 4090]",
            "GeForce RTX 4090",
        ),
        (Maker::Other, "Virtio 1.0 GPU", "Virtio 1.0"),
    ] {
        assert_eq!(short_name(maker, listed), shown, "{listed}");
    }
}
