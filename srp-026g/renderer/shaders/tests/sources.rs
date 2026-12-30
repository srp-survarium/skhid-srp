// SPDX-License-Identifier: GPL-3.0-or-later
//! naga reads every source: that it is WGSL, that it is valid within WebGPU, and that naga lays out what is shared
//! as the Rust types say.

use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{AddressSpace, Module, ShaderStage, TypeInner};
use shaders::bind::{Bound, Reads, Stages};
use shaders::decal::{self, DecalRow, LookRow};
use shaders::finish::{self, FinishRow};
use shaders::present::{self, PresentRow};
use shaders::shared::{SharedStruct, Struct};
use shaders::surface::{self, Form, Pass, Program, SurfaceRow};
use shaders::target::Target;
use shaders::view::{Moment, View};
use shaders::weather::{AirRow, LayerRow, WeatherRow};
use shaders::{sky, texels};

fn read(source: &str) -> Module {
    let module = wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    // No capability is one that a browser may lack.
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    module
}

#[test]
fn a_struct_lies_in_wgsl_as_in_rust() {
    let of_decals = [
        Reads::Whole(Target::Depth),
        Reads::Own(Target::Surface),
        Reads::Own(Target::Normal),
    ];
    lie_alike(
        &read(&surface::source()),
        &[Moment::STRUCT, View::STRUCT, SurfaceRow::STRUCT],
    );
    lie_alike(
        &read(&decal::source(&of_decals)),
        &[View::STRUCT, DecalRow::STRUCT, LookRow::STRUCT],
    );
    lie_alike(
        &read(&sky::source(&[Reads::Own(Target::Depth)])),
        &[LayerRow::STRUCT, WeatherRow::STRUCT, AirRow::STRUCT],
    );
    lie_alike(
        &read(&finish::source(&[Reads::Own(Target::Light)])),
        &[FinishRow::STRUCT],
    );
    lie_alike(
        &read(&present::source(&present::READS)),
        &[PresentRow::STRUCT],
    );
}

fn lie_alike(module: &Module, all: &[Struct]) {
    for &Struct { name, size, fields } in all {
        let (_, found) = (module.types.iter())
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .expect("the source declares it");
        let TypeInner::Struct { members, span } = &found.inner else {
            panic!("{name} is no struct");
        };
        assert_eq!(*span as usize, size, "{name}");
        let in_wgsl = members
            .iter()
            .map(|m| (m.name.as_deref(), m.offset as usize));
        let in_rust = fields.iter().map(|f| (Some(f.name), f.offset));
        assert!(in_wgsl.eq(in_rust), "{name}");
        let mut layouter = naga::proc::Layouter::default();
        layouter
            .update(module.to_ctx())
            .expect("the module is valid");
        for (member, field) in members.iter().zip(fields) {
            assert_eq!(
                layouter[member.ty].size as usize, field.size,
                "{name}.{}",
                field.name
            );
        }
    }
}

#[test]
fn every_program_has_its_entry_points_and_uses_only_what_its_stage_sees() {
    let source = surface::source();
    let module = read(&source);
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .expect("it was valid before");
    for pass in [Pass::Thin, Pass::Materials, Pass::Lacking] {
        for form in Form::ALL {
            let program = Program::of(pass, form);
            for (name, stage, sees) in [
                (program.vertex, ShaderStage::Vertex, Stages::Vertex),
                (program.pixel, ShaderStage::Fragment, Stages::Pixel),
            ] {
                let entry = (module.entry_points.iter())
                    .position(|entry| entry.name == name && entry.stage == stage)
                    .unwrap_or_else(|| panic!("no {stage:?} program {name}"));
                for (handle, variable) in module.global_variables.iter() {
                    let Some(place) = variable.binding else {
                        continue;
                    };
                    if info.get_entry_point(entry)[handle].is_empty() {
                        continue;
                    }
                    let binding =
                        surface::groups()[place.group as usize].bindings[place.binding as usize];
                    assert_eq!(binding.seen_by, sees, "{name} uses {}", binding.name);
                }
            }
        }
    }
    let textures = (module.global_variables.iter())
        .filter(|(_, v)| v.space == AddressSpace::Handle)
        .filter(|(_, v)| matches!(module.types[v.ty].inner, TypeInner::Image { .. }));
    let bound = surface::groups()
        .iter()
        .flat_map(|g| g.bindings.clone())
        .filter(|b| b.bound == Bound::Texture)
        .count();
    assert_eq!(textures.count(), bound);
    assert!(bound <= 16, "WebGPU allows 16 textures a stage");
}

#[test]
fn the_program_of_the_texels_is_wgsl() {
    read(&texels::source());
}
