//! What tells of sight, told to one who cannot see (Blind prophet) in words of feeling: each
//! such message has a twin, `ID_felt`, of the same roles. A new message that tells the player
//! what they see gets its row here.

use crate::lang::{Arg, MessageId, Msg, Role};
use crate::msg;
use std::collections::BTreeMap;

const FELT: &[(MessageId, MessageId)] = &[
    (msg::allies::LOOKS_BACK, msg::allies::LOOKS_BACK_FELT),
    (msg::allies::SET_ON_UNSEEN, msg::allies::SET_ON_UNSEEN_FELT),
    (
        msg::character::NO_ONE_TO_STARE_AT,
        msg::character::NO_ONE_TO_STARE_AT_FELT,
    ),
    (
        msg::classes::NO_ONE_UNDER_HEX,
        msg::classes::NO_ONE_UNDER_HEX_FELT,
    ),
    (
        msg::classes::NOBODY_THERE_TO_CHARGE,
        msg::classes::NOBODY_THERE_TO_CHARGE_FELT,
    ),
    (msg::creatures::APPEAR, msg::creatures::APPEAR_FELT),
    (
        msg::creatures::LOOKS_BETTER,
        msg::creatures::LOOKS_BETTER_FELT,
    ),
    (
        msg::creatures::PURSUER_NEARS,
        msg::creatures::PURSUER_NEARS_FELT,
    ),
    (msg::levels::NO_WAY_DOWN, msg::levels::NO_WAY_DOWN_FELT),
    (msg::levels::NO_WAY_UP, msg::levels::NO_WAY_UP_FELT),
    (
        msg::levels::SEE_EACH_OTHER,
        msg::levels::SEE_EACH_OTHER_FELT,
    ),
    (msg::levels::SEE_HERE, msg::levels::SEE_HERE_FELT),
    (
        msg::levels::SEE_HERE_FOR_SALE,
        msg::levels::SEE_HERE_FOR_SALE_FELT,
    ),
    (msg::levels::SPOT_AHEAD, msg::levels::SPOT_AHEAD_FELT),
    (msg::levels::SPOT_ON_ROAD, msg::levels::SPOT_ON_ROAD_FELT),
    (msg::levels::SPOT_ON_TRAIL, msg::levels::SPOT_ON_TRAIL_FELT),
    (msg::magic::LOOKS_BETTER, msg::magic::LOOKS_BETTER_FELT),
    (msg::magic::NO_ONE_TO_HEX, msg::magic::NO_ONE_TO_HEX_FELT),
    (msg::magic::VANISHES, msg::magic::VANISHES_FELT),
    (
        msg::skills::NO_ONE_TO_INTIMIDATE,
        msg::skills::NO_ONE_TO_INTIMIDATE_FELT,
    ),
    (
        msg::skills::NO_ONE_TO_MARK,
        msg::skills::NO_ONE_TO_MARK_FELT,
    ),
    (
        msg::skills::NO_ONE_TO_STEAL_FROM,
        msg::skills::NO_ONE_TO_STEAL_FROM_FELT,
    ),
    (
        msg::talk::NO_ONE_TO_TALK_TO,
        msg::talk::NO_ONE_TO_TALK_TO_FELT,
    ),
    (msg::turn::COMES_INTO_VIEW, msg::turn::COMES_INTO_VIEW_FELT),
    (
        msg::turn::STOP_EXPLORING_THING,
        msg::turn::STOP_EXPLORING_THING_FELT,
    ),
    (
        msg::turn::THROW_VOICE_ONLY_SEEN,
        msg::turn::THROW_VOICE_ONLY_SEEN_FELT,
    ),
    (
        msg::turn::TOO_DARK_TO_EXPLORE,
        msg::turn::TOO_DARK_TO_EXPLORE_FELT,
    ),
];

/// `msg` in words of feeling, the messages inside it too.
pub(super) fn felt(mut msg: Msg) -> Msg {
    swap(&mut msg.id, &mut msg.args);
    msg
}

fn swap(id: &mut MessageId, args: &mut BTreeMap<Role, Arg>) {
    if let Some((_, twin)) = FELT.iter().find(|(seen, _)| seen == id) {
        *id = twin.clone();
    }
    for arg in args.values_mut() {
        if let Arg::Msg { id, args } = arg {
            swap(id, args);
        }
    }
}
