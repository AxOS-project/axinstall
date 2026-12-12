mod args;
mod functions;
mod internal;
mod logging;

#[cfg(test)]
mod test;

use crate::args::{BootloaderSubcommand, Command, Opt, UsersSubcommand};
use crate::functions::*;
use clap::Parser;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        println!("Panic occurred: {:?}", info);
    }));
    let opt: Opt = Opt::parse();
    logging::init(opt.verbose);
    run(opt);
}

/// Runs the command selected on the command line.
fn run(opt: Opt) {
    match opt.command {
        Command::Partition(args) => {
            let mut partitions = args.partitions;
            partition::partition(args.device, args.mode, args.efi, &mut partitions);
        }
        Command::InstallBase(args) => {
            base::install_base_packages(args.kernel, args.secure_boot);
        }
        Command::SetupKeyring => {
            base::setup_archlinux_keyring();
        }
        Command::GenFstab => {
            base::genfstab();
        }
        Command::Bootloader { subcommand } => match subcommand {
            BootloaderSubcommand::GrubEfi { efidir, secure_boot } => {
                base::install_bootloader_efi(efidir, secure_boot);
            }
            BootloaderSubcommand::GrubLegacy { device } => {
                base::install_bootloader_legacy(device);
            }
        },
        Command::Locale(args) => {
            locale::set_locale(args.locales.join(" "));
            locale::set_keyboard(&args.keyboard);
            locale::set_timezone(&args.timezone);
        }
        Command::Networking(args) => {
            if args.ipv6 {
                network::create_hosts();
                network::enable_ipv6()
            } else {
                network::create_hosts();
            }
            network::set_hostname(&args.hostname);
        }
        Command::Swap { size } => {
            base::enable_swap(size);
        }
        Command::CopyLive => {
            base::copy_live_config();
        }
        Command::Nvidia => {
            base::install_nvidia();
        }
        Command::Config { config } => {
            crate::internal::config::read_config(config);
        }
        Command::Desktops { desktop } => {
            desktops::install_desktop_setup(desktop);
        }
        Command::Users { subcommand } => match subcommand {
            UsersSubcommand::NewUser(args) => {
                users::new_user(
                    &args.username,
                    args.hasroot,
                    &args.password,
                    true,
                    &args.shell,
                );
            }
            UsersSubcommand::RootPass { password } => {
                users::root_pass(&password);
            }
        },
        Command::InstallFlatpak => {
            base::install_flatpak();
        }
    }
}
