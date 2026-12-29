//! Small AVM2 differences that occur inside the game's controls.
//! Restrict each translation to the exact method selected in movie.rs.
#![forbid(unsafe_code)]

use super::{Error, Result, name_of};
use ruffle_core::swf::{
    avm2::{read, types::*, write},
    extensions::ReadSwfExt,
};
use std::collections::BTreeMap;

/// Frame 91 of ButtonChatTabBottom removes and replaces the background
/// at depth two. Its enter-frame validation can run between the two.
/// Skip just background.mouseEnabled = false while the child is absent.
pub(super) fn tab_background(pool: &ConstantPool, body: &mut MethodBody) -> Result<()> {
    let mut changed = false;
    expand(body, |op, tail| {
        if let Op::GetProperty { index } = op
            && name_of(pool, *index) == Some(b"background")
        {
            let mut reader = read::Reader::new(tail);
            if matches!(reader.read_op()?, Op::PushFalse)
                && let Op::SetProperty { index } = reader.read_op()?
                && name_of(pool, index) == Some(b"mouseEnabled")
            {
                if changed {
                    return Err(Error::Movie("ambiguous chat background"));
                }
                changed = true;
                let skip = reader.pos(tail) as i32;
                return Ok(vec![
                    op.clone(),
                    Op::Dup,
                    Op::IfTrue { offset: 5 },
                    Op::Pop,
                    Op::Jump { offset: skip },
                ]);
            }
        }
        Ok(Vec::new())
    })?;
    if !changed {
        return Err(Error::Movie("missing chat tab background"));
    }
    // The duplicate replaces the boolean already budgeted by the write.
    Ok(())
}

/// LobbyChat.findAppropriateTab calls addMessage on a dynamically
/// selected LobbyChatTab. Its namespace set includes their common
/// package, but only GFx resolves the tab's protected method there.
/// Give just that method package visibility in this instance's copy.
pub(super) fn receive_message(pool: &mut ConstantPool, member: &mut Trait) -> Result<()> {
    let Some(Multiname::QName { namespace, name }) = member
        .name
        .0
        .checked_sub(1)
        .and_then(|i| pool.multinames.get(i as usize))
    else {
        return Err(Error::Movie("unexpected chat tab method"));
    };
    let name = *name;
    let current = namespace
        .0
        .checked_sub(1)
        .and_then(|i| pool.namespaces.get(i as usize));
    if matches!(
        current,
        Some(Namespace::Package(_) | Namespace::PackageInternal(_))
    ) {
        return Ok(());
    }
    if !matches!(current, Some(Namespace::Protected(_))) {
        return Err(Error::Movie("unexpected chat tab namespace"));
    }
    let package = pool
        .namespaces
        .iter()
        .position(|ns| {
            let Namespace::PackageInternal(key) = ns else {
                return false;
            };
            key.0
                .checked_sub(1)
                .and_then(|i| pool.strings.get(i as usize))
                .is_some_and(|s| s == b"survarium.chat")
        })
        .ok_or(Error::Movie("missing chat tab package"))?;
    pool.multinames.push(Multiname::QName {
        namespace: Index::new(package as u32 + 1),
        name,
    });
    member.name = Index::new(pool.multinames.len() as u32);
    Ok(())
}

/// GFx allows a listener to omit its unused Event argument, and a
/// callback its data. These methods are called with one argument and
/// may also be called without. Keep both calls valid without relaxing
/// other signatures or changing the method's identity: one optional,
/// untyped parameter, in local 1. A method with temporaries used that
/// local for the first of them, so it must write it before any read.
pub(super) fn event_listeners(bytes: &[u8], names: &[&[u8]]) -> Result<Vec<u8>> {
    let mut abc = read::Reader::new(bytes).read()?;
    let mut found = 0;
    for listener in abc.instances.iter().flat_map(|class| &class.traits) {
        let TraitKind::Method { method, .. } = listener.kind else {
            continue;
        };
        if !name_of(&abc.constant_pool, listener.name).is_some_and(|s| names.contains(&s)) {
            continue;
        }
        found += 1;
        let signature = abc
            .methods
            .get_mut(method.0 as usize)
            .ok_or(Error::Movie("invalid listener"))?;
        if !signature.params.is_empty()
            || signature
                .flags
                .intersects(MethodFlags::NEED_REST | MethodFlags::NEED_ARGUMENTS)
        {
            continue;
        }
        let body = abc
            .method_bodies
            .iter_mut()
            .find(|b| b.method == method)
            .ok_or(Error::Movie("missing listener body"))?;
        let mut reader = read::Reader::new(&body.code);
        while !reader.as_slice().is_empty() {
            match reader.read_op()? {
                Op::SetLocal { index: 1 } | Op::Kill { index: 1 } => break,
                Op::GetLocal { index: 1 }
                | Op::IncLocal { index: 1 }
                | Op::IncLocalI { index: 1 }
                | Op::DecLocal { index: 1 }
                | Op::DecLocalI { index: 1 } => {
                    return Err(Error::Movie("listener reads its first local unset"));
                }
                Op::HasNext2 { .. } => {
                    return Err(Error::Movie("listener iterates before its first local"));
                }
                _ => (),
            }
        }
        signature.params.push(MethodParam {
            name: signature
                .flags
                .contains(MethodFlags::HAS_PARAM_NAMES)
                .then(|| Index::new(0)),
            kind: Index::new(0),
            default_value: Some(DefaultValue::Undefined),
        });
        signature.flags.insert(MethodFlags::HAS_OPTIONAL);
        body.num_locals = body.num_locals.max(2);
    }
    if found != names.len() {
        return Err(Error::Movie("missing listener"));
    }
    let mut output = Vec::new();
    write::Writer::new(&mut output).write(abc)?;
    Ok(output)
}

/// Both the disabled menu tab and the non-local scoreboard row clear the
/// previous tint by assigning null. Flash requires an identity transform
/// instead (error 2007). Reuse the same class as the tinted branch.
pub(super) fn tint(pool: &ConstantPool, body: &mut MethodBody) -> Result<()> {
    let class = (1..=pool.multinames.len())
        .map(|n| Index::new(n as u32))
        .find(|&index| name_of(pool, index) == Some(b"ColorTransform"))
        .ok_or(Error::Movie("missing tint class"))?;
    expand(body, |op, tail| {
        if let Op::PushNull = op
            && let Op::SetProperty { index } = read::Reader::new(tail).read_op()?
            && name_of(pool, index) == Some(b"colorTransform")
        {
            return Ok(vec![
                Op::GetLex { index: class },
                Op::Construct { num_args: 0 },
            ]);
        }
        Ok(Vec::new())
    })
}

/// CLIK's draw asks a slider to play a state label. The one-frame
/// sliders have no labels and GFx ignores this call. Inventing a label
/// instead causes gotoAndPlay to run the Video tab's frame script while
/// it is still constructing the gamma slider's parent.
pub(super) fn slider(pool: &mut ConstantPool, body: &mut MethodBody) -> Result<()> {
    pool.namespaces.push(Namespace::Package(Index::new(0)));
    pool.strings.push(b"totalFrames".to_vec());
    pool.multinames.push(Multiname::QName {
        namespace: Index::new(pool.namespaces.len() as u32),
        name: Index::new(pool.strings.len() as u32),
    });
    let frames = Index::new(pool.multinames.len() as u32);
    let mut changed = false;
    expand(body, |op, tail| {
        if let Op::CallProperty { index, num_args: 1 } = op
            && name_of(pool, *index) == Some(b"gotoAndPlay")
            && matches!(read::Reader::new(tail).read_op()?, Op::Pop)
        {
            if changed {
                return Err(Error::Movie("ambiguous slider state"));
            }
            changed = true;
            // The receiver and label are already on the stack. For a
            // single frame, consume both and leave the void result for
            // the following pop. All other sliders run the same call.
            let skip = [
                Op::Pop,
                Op::Pop,
                Op::PushUndefined,
                Op::Jump {
                    offset: encoded_len(std::slice::from_ref(op))?,
                },
            ];
            let mut ops = vec![
                Op::GetLocal { index: 0 },
                Op::GetProperty { index: frames },
                Op::PushByte { value: 1 },
                Op::IfNe {
                    offset: encoded_len(&skip)?,
                },
            ];
            ops.extend(skip);
            ops.push(op.clone());
            return Ok(ops);
        }
        Ok(Vec::new())
    })?;
    if !changed {
        return Err(Error::Movie("missing slider state"));
    }
    body.max_stack = body
        .max_stack
        .checked_add(2)
        .ok_or(Error::Movie("oversized stack"))?;
    Ok(())
}

/// The replay's sole sort is on "team", after grouping reconnects.
/// The original stack contains the rows followed by the field name.
pub(super) fn roster(
    pool: &ConstantPool,
    body: &mut MethodBody,
    port: Index<Multiname>,
    order: Index<Multiname>,
) -> Result<()> {
    let mut team = false;
    let mut changed = false;
    expand(body, |op, tail| {
        let by_team = std::mem::take(&mut team);
        if let Op::PushString { value } = op {
            team = value
                .0
                .checked_sub(1)
                .and_then(|n| pool.strings.get(n as usize))
                .is_some_and(|s| s == b"team");
        } else if by_team
            && let Op::CallProperty { index, num_args: 1 } = op
            && name_of(pool, *index) == Some(b"sortOn")
            && matches!(read::Reader::new(tail).read_op()?, Op::Pop)
        {
            if changed {
                return Err(Error::Movie("ambiguous roster sort"));
            }
            changed = true;
            // The mounted movie discards the result with a separate
            // pop. Leave that instruction and its stack input intact.
            return Ok(vec![
                Op::Pop,
                Op::GetLex { index: port },
                Op::Swap,
                Op::CallProperty {
                    index: order,
                    num_args: 1,
                },
            ]);
        }
        Ok(Vec::new())
    })?;
    if !changed {
        return Err(Error::Movie("missing roster sort"));
    }
    Ok(())
}

fn encoded_len(ops: &[Op]) -> Result<i32> {
    let mut bytes = Vec::new();
    let mut writer = write::Writer::new(&mut bytes);
    for op in ops {
        writer.write_op(op)?;
    }
    i32::try_from(bytes.len()).map_err(|_| Error::Movie("long replacement"))
}

/// MessageApply and MessageExit pass their data to every onYes. GFx
/// discards it for zero-argument methods (Quit, Leave Match, ...).
/// Calling those with the extra argument in AVM2 raises #1063, after
/// the dialog has already closed. Keep the receiver and pass data to
/// the other methods exactly as before.
pub(super) fn confirmation(pool: &mut ConstantPool, body: &mut MethodBody) -> Result<()> {
    pool.strings.push(b"length".to_vec());
    pool.namespaces.push(Namespace::Package(Index::new(0)));
    pool.multinames.push(Multiname::QName {
        namespace: Index::new(pool.namespaces.len() as u32),
        name: Index::new(pool.strings.len() as u32),
    });
    let length = Index::new(pool.multinames.len() as u32);
    let data = body.num_locals;
    let mut changed = false;
    expand(body, |op, _| {
        if !matches!(op, Op::Call { num_args: 1 }) {
            return Ok(vec![]);
        }
        if changed {
            return Err(Error::Movie("ambiguous confirmation callback"));
        }
        changed = true;
        // [function, receiver, data] -> [receiver, function, length].
        // The call's result stays in the same slot on either path.
        let with_data = [Op::Swap, Op::GetLocal { index: data }, op.clone()];
        let without_data = [Op::Swap, Op::Call { num_args: 0 }];
        let mut ops = vec![
            Op::SetLocal { index: data },
            Op::Swap,
            Op::Dup,
            Op::GetProperty { index: length },
            Op::IfFalse {
                offset: encoded_len(&with_data)? + 4,
            },
        ];
        ops.extend(with_data);
        ops.push(Op::Jump {
            offset: encoded_len(&without_data)?,
        });
        ops.extend(without_data);
        Ok(ops)
    })?;
    if !changed {
        return Err(Error::Movie("missing confirmation callback"));
    }
    body.num_locals = data.checked_add(1).ok_or(Error::Movie("too many locals"))?;
    Ok(())
}

/// setupInventoryData can run while the seller bar is still empty and
/// selectedIndex is -1. Use Faction.NONE (0) for a missing selection,
/// as the other inventory filters do. A selected seller keeps its id.
pub(super) fn inventory(pool: &ConstantPool, body: &mut MethodBody) -> Result<()> {
    let mut changed = false;
    expand(body, |op, _| {
        if let Op::GetProperty { index } = op
            && name_of(pool, *index) == Some(b"faction_id")
        {
            if changed {
                return Err(Error::Movie("ambiguous seller selection"));
            }
            changed = true;
            return Ok(vec![
                Op::Dup,
                Op::IfTrue { offset: 7 },
                Op::Pop,
                Op::PushByte { value: 0 },
                Op::Jump {
                    offset: encoded_len(std::slice::from_ref(op))?,
                },
                op.clone(),
            ]);
        }
        Ok(Vec::new())
    })?;
    if !changed {
        return Err(Error::Movie("missing seller selection"));
    }
    body.max_stack = body
        .max_stack
        .checked_add(1)
        .ok_or(Error::Movie("oversized stack"))?;
    Ok(())
}

/// The generic notification writes data.label even for specialized
/// notifications with no such field. GFx clears the text in that case.
/// Flash throws #2007 before the match renderer can write its result.
/// Restrict this to the base renderer's sole text assignment.
pub(super) fn notification(pool: &mut ConstantPool, body: &mut MethodBody) -> Result<()> {
    pool.strings.push(vec![]);
    let empty = Index::new(pool.strings.len() as u32);
    let mut changed = false;
    expand(body, |op, _| {
        if let Op::SetProperty { index } = op
            && name_of(pool, *index) == Some(b"text")
        {
            if changed {
                return Err(Error::Movie("ambiguous notification label"));
            }
            changed = true;
            // Loose comparison with null covers undefined, preserving
            // other values including zero and false.
            let clear = [Op::Pop, Op::PushString { value: empty }];
            let mut ops = vec![
                Op::Dup,
                Op::PushNull,
                Op::IfNe {
                    offset: encoded_len(&clear)?,
                },
            ];
            ops.extend(clear);
            ops.push(op.clone());
            return Ok(ops);
        }
        Ok(Vec::new())
    })?;
    if !changed {
        return Err(Error::Movie("missing notification label"));
    }
    body.max_stack = body
        .max_stack
        .checked_add(2)
        .ok_or(Error::Movie("oversized stack"))?;
    Ok(())
}

/// The old ammo weight adjustment probes slot.id before reading other
/// legacy fields. Current ItemData only has itemId and dictId. A missing
/// id is undefined in GFx. Keep the original read for slots with an id.
pub(super) fn legacy_slots(pool: &mut ConstantPool, body: &mut MethodBody) -> Result<()> {
    pool.strings.push(b"id".to_vec());
    let key = Index::new(pool.strings.len() as u32);
    expand(body, |op, _| {
        if let Op::GetProperty { index } = op
            && name_of(pool, *index) == Some(b"id")
        {
            // The input can contain a wide U30 even for a small index.
            // Jump over exactly the encoding the writer will produce.
            return Ok(vec![
                Op::Dup,
                Op::PushString { value: key },
                Op::Swap,
                Op::In,
                Op::IfTrue { offset: 6 },
                Op::Pop,
                Op::PushUndefined,
                Op::Jump {
                    offset: encoded_len(std::slice::from_ref(op))?,
                },
                op.clone(),
            ]);
        }
        Ok(Vec::new())
    })?;
    body.max_stack = body
        .max_stack
        .checked_add(2)
        .ok_or(Error::Movie("oversized stack"))?;
    Ok(())
}

/// Methods of the player's own classes that GFx answers differently.
/// The port puts its version of each on a prototype under the second
/// name (SkhidMoviePort.attach), taking the same receiver and arguments.
const GFX_METHODS: [(&[u8], &[u8]); 3] = [
    // GFx tests the point of hitTestPoint in stage coordinates, and the
    // movies pass it `stageX` and `stageY`. Flash, and the pinned
    // player, read the point in the coordinates of the document, which
    // each movie scales to the window: at any size but its own, a press
    // on the Rooms PIN picked a room's row instead.
    (b"hitTestPoint", b"skhidHitTestPoint"),
    // Rows that compare equal keep GFx's order (its sort at 0x72B4A0:
    // stable up to nine rows). The player's own sort moves two tied
    // rows at each call: a scoreboard of equal scores changed places
    // at every update.
    (b"sortOn", b"skhidSortOn"),
    (b"sort", b"skhidSort"),
];

/// Call the port's version of each of GFX_METHODS. Only the name in the
/// constant pool changes, so no instruction moves. A script that
/// declares a method of such a name keeps it for the declaration.
pub(super) fn gfx_methods(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    if !GFX_METHODS
        .iter()
        .any(|(name, _)| bytes.windows(name.len()).any(|window| window == *name))
    {
        return Ok(None);
    }
    let mut abc = read::Reader::new(bytes).read()?;
    let port_name = |pool: &ConstantPool, index| {
        let name = name_of(pool, index)?;
        GFX_METHODS
            .iter()
            .find_map(|(method, port)| (*method == name).then_some(*port))
    };
    let mut called = Vec::new();
    for body in &abc.method_bodies {
        let mut reader = read::Reader::new(&body.code);
        while !reader.as_slice().is_empty() {
            let (index, call) = match reader.read_op()? {
                Op::CallProperty { index, .. } | Op::CallPropVoid { index, .. } => (index, true),
                Op::CallPropLex { index, .. }
                | Op::CallSuper { index, .. }
                | Op::CallSuperVoid { index, .. }
                | Op::ConstructProp { index, .. }
                | Op::DeleteProperty { index }
                | Op::FindPropStrict { index }
                | Op::FindProperty { index }
                | Op::GetLex { index }
                | Op::GetProperty { index }
                | Op::GetSuper { index }
                | Op::InitProperty { index }
                | Op::SetProperty { index }
                | Op::SetSuper { index } => (index, false),
                _ => continue,
            };
            let Some(port) = port_name(&abc.constant_pool, index) else {
                continue;
            };
            if !call {
                return Err(Error::Movie("a GFx method used other than as a call"));
            }
            if !called.contains(&(index, port)) {
                called.push((index, port));
            }
        }
    }
    if called.is_empty() {
        return Ok(None);
    }
    let pool = &mut abc.constant_pool;
    for (index, port) in called {
        pool.strings.push(port.to_vec());
        let port = Index::new(pool.strings.len() as u32);
        let entry = index.0 as usize - 1;
        let declared = pool.multinames[entry].clone();
        pool.multinames.push(declared);
        let kept = Index::new(pool.multinames.len() as u32);
        // A prototype's names are public. The compiler names a method
        // of a typed Array in the AS3 namespace.
        pool.namespaces.push(Namespace::Package(Index::new(0)));
        pool.multinames[entry] = Multiname::QName {
            namespace: Index::new(pool.namespaces.len() as u32),
            name: port,
        };
        let traits = abc
            .instances
            .iter_mut()
            .flat_map(|class| &mut class.traits)
            .chain(abc.classes.iter_mut().flat_map(|class| &mut class.traits))
            .chain(abc.scripts.iter_mut().flat_map(|script| &mut script.traits))
            .chain(
                abc.method_bodies
                    .iter_mut()
                    .flat_map(|body| &mut body.traits),
            );
        for item in traits {
            if item.name == index {
                item.name = kept;
            }
        }
    }
    let mut output = Vec::new();
    write::Writer::new(&mut output).write(abc)?;
    Ok(Some(output))
}

fn relative(op: &mut Op) -> Option<&mut i32> {
    match op {
        Op::IfEq { offset }
        | Op::IfFalse { offset }
        | Op::IfGe { offset }
        | Op::IfGt { offset }
        | Op::IfLe { offset }
        | Op::IfLt { offset }
        | Op::IfNe { offset }
        | Op::IfNge { offset }
        | Op::IfNgt { offset }
        | Op::IfNle { offset }
        | Op::IfNlt { offset }
        | Op::IfStrictEq { offset }
        | Op::IfStrictNe { offset }
        | Op::IfTrue { offset }
        | Op::Jump { offset } => Some(offset),
        _ => None,
    }
}

/// Preserve instruction boundaries through an edit. SWF branch distances
/// are signed 24-bit values relative to the *end* of a branch. None of the
/// supported methods contains a switch or exception handler.
fn expand(
    body: &mut MethodBody,
    mut replacement: impl FnMut(&Op, &[u8]) -> Result<Vec<Op>>,
) -> Result<()> {
    if !body.exceptions.is_empty() {
        return Err(Error::Movie("unexpected lobby exception handler"));
    }
    let mut reader = read::Reader::new(&body.code);
    let mut positions = BTreeMap::new();
    let mut branches = Vec::new();
    let mut code = Vec::new();
    while !reader.as_slice().is_empty() {
        let start = reader.pos(&body.code);
        positions.insert(start, code.len());
        let mut op = reader.read_op()?;
        let end = reader.pos(&body.code);
        if matches!(op, Op::LookupSwitch(_)) {
            return Err(Error::Movie("unexpected lobby switch"));
        }
        if let Some(offset) = relative(&mut op) {
            let target = end
                .checked_add_signed(*offset as isize)
                .ok_or(Error::Movie("invalid lobby jump"))?;
            branches.push((code.len(), target, op));
            code.extend_from_slice(&body.code[start..end]);
        } else {
            let ops = replacement(&op, reader.as_slice())?;
            if ops.is_empty() {
                code.extend_from_slice(&body.code[start..end]);
            } else {
                let mut writer = write::Writer::new(&mut code);
                for new in ops {
                    writer.write_op(&new)?;
                }
            }
        }
    }
    positions.insert(body.code.len(), code.len());
    for (start, target, mut op) in branches {
        let new = *positions
            .get(&target)
            .ok_or(Error::Movie("unaligned lobby jump"))?;
        let delta = new as i64 - (start + 4) as i64;
        if !(-0x800000..0x800000).contains(&delta) {
            return Err(Error::Movie("long lobby jump"));
        }
        *relative(&mut op).ok_or(Error::Movie("missing lobby branch"))? = delta as i32;
        write::Writer::new(&mut code[start..start + 4]).write_op(&op)?;
    }
    body.code = code;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assemble(ops: &[Op]) -> Vec<u8> {
        let mut bytes = vec![];
        let mut writer = write::Writer::new(&mut bytes);
        for op in ops {
            writer.write_op(op).unwrap();
        }
        bytes
    }

    fn method(ops: &[Op]) -> MethodBody {
        MethodBody {
            method: Index::new(0),
            max_stack: 1,
            num_locals: 1,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: assemble(ops),
            exceptions: vec![],
            traits: vec![],
        }
    }

    #[test]
    fn growth_moves_forward_and_backward_branches_to_the_same_operations() {
        let mut body = method(&[
            Op::Label,
            Op::PushTrue,
            Op::IfFalse { offset: 6 },
            Op::PushNull,
            Op::Pop,
            Op::Jump { offset: -12 },
            Op::ReturnVoid,
        ]);
        expand(&mut body, |op, _| {
            Ok(if *op == Op::PushNull {
                vec![
                    Op::GetLex {
                        index: Index::new(1),
                    },
                    Op::Construct { num_args: 0 },
                ]
            } else {
                vec![]
            })
        })
        .unwrap();
        assert_eq!(
            body.code,
            assemble(&[
                Op::Label,
                Op::PushTrue,
                Op::IfFalse { offset: 9 },
                Op::GetLex {
                    index: Index::new(1)
                },
                Op::Construct { num_args: 0 },
                Op::Pop,
                Op::Jump { offset: -15 },
                Op::ReturnVoid,
            ])
        );
    }

    #[test]
    fn branch_into_an_operand_cannot_be_relocated() {
        let mut body = method(&[Op::Jump { offset: -1 }, Op::ReturnVoid]);
        let original = body.code.clone();
        assert!(expand(&mut body, |_, _| Ok(vec![])).is_err());
        assert_eq!(body.code, original);
    }
}
