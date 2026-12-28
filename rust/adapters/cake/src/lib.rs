use ccusage_adapter_common::source::{EntryDescriptor, EntrySource, LoadContext};
use ccusage_core::{LoadedEntry, Result, cli, cli::AgentCommandArgs};

mod loader;
mod parser;
mod paths;
#[cfg(test)]
mod report;

pub struct Cake;

pub static SOURCE: Cake = Cake;

impl EntrySource for Cake {
    fn descriptor(&self) -> EntryDescriptor {
        EntryDescriptor {
            session: ccusage_adapter_common::source::SessionShape::WithActivity,
            ..EntryDescriptor::standard("cake", "Cake")
        }
    }

    fn load_entries(&self, cx: &LoadContext<'_>) -> Result<Vec<LoadedEntry>> {
        loader::load_entries(cx)
    }
}

pub fn run(args: AgentCommandArgs) -> Result<()> {
    SOURCE.run_focused(args)
}
