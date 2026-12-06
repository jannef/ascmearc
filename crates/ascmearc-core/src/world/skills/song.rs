//! Songs (the Music skill's uses; #870, #2792): the one place a song is sung.
//!
//! A song is a `[[song]]` of `data/rules/songs.toml` ([`crate::content::SongDef`]), sung from
//! the abilities menu ([`Ability::Song`], `sing:inspire`) by whoever is trained in Music (the
//! skill with the `song_degrees` benefit) and holds the song's `least` of it, as Tame is
//! Handle animal's. A talent only enhances it ([`crate::talent::SongMods`]: the bard's Rousing
//! song makes Inspire cheaper, Virtuoso every song free and a degree greater).
//! [`World::sing`] pays its one cost (its resource, Inspire's Inspiration, or its mana),
//! makes its noise ([`Act::Sing`], a voice of [`crate::noise::SONG_NOISE`] where the singer
//! stands: those who hear it and do not see the singer come to look, as for any noise), then
//! gives its status: a song on the singer (Inspire) gives it `severity` degrees plus what the
//! singer's Music adds ([`Effect::SongDegrees`]), at most the status's `max`. Then the Presence
//! mark ([`StatUse::Inspired`]) and Music's ([`Use::Song`]), and the time of a `song`.
//!
//! **The pool.** The player holds the alternative resource a song they may sing is paid in from
//! the moment they may sing it ([`World::hold_song_pools`], after every action and as a run
//! begins): Inspiration comes with Inspire, at its start (0), and their kills build it.
//!
//! A song on its hearers ([`SongOn::Hearers`], the Lullaby, #873) is sung over every creature
//! that **hears** it (the Sing noise's hearers, asked before it is made, as War cry asks them:
//! ground truth, so an unseen or invisible foe in earshot is checked like any other) and is
//! hostile to the singer ([`World::stance`]); friends, allies, and the peaceful only hear it.
//! Each, in actor-id order, checks its `check` stat's modifier (and its talents' checks of that
//! stat) against the song's `difficulty` plus the singer's Music craft ([`Effect::SongCraft`],
//! read here and nowhere else), two gameplay draws apiece. Failed, it suffers the song's status
//! at the song's degrees, caused by the singer; made, nothing. The player is told how those they
//! see took it. A song with no hostile to hear it is sung all the same (the cost, the noise,
//! the marks): who hears is the world's, never the player's to know.
//!
//! Refused, taking no time and nothing spent: a song they may not sing (untrained, too little
//! Music, or no such song), one that is unavailable ([`Ability::unavailable`]: too little to pay
//! it, or a status that blocks the `song` action, Silenced), and on the overworld (it is
//! silent). Nothing is drawn but the training marks and a hearers song's checks.

use crate::ability::Ability;
use crate::action::Event;
use crate::check;
use crate::content::{ActionKind, SongCost, SongId, SongOn, Stance, StatUse, StatusId};
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::classes::class::hold;
use crate::world::{Actor, ActorId, Spent, World};

impl Actor {
    /// Song `id` as this actor sings it, if it may ([`Ability::Song`]'s holder): the data's,
    /// enhanced by its talents.
    pub fn song(
        &self,
        content: &crate::content::Content,
        id: SongId,
    ) -> Option<crate::talent::Song> {
        if !Ability::Song(id).had_by(self, content) {
            return None;
        }
        let def = content.songs().get(id);
        Some(self.talent_mods(content).song.song(id, def))
    }
}

impl World {
    /// `sing:ID` ([`crate::action::Action::Sing`]): the player sings song `id` (see the module
    /// docs).
    pub(in crate::world) fn sing(&mut self, id: &str, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let Some(id) = content.songs().id(id) else {
            self.say(msg::classes::NO_SUCH_ABILITY);
            return Spent::Nothing;
        };
        let ability = Ability::Song(id);
        let Some(song) = self.state.player().song(&content, id) else {
            self.say(msg::classes::NO_SUCH_ABILITY);
            return Spent::Nothing;
        };
        if let Some(why) = ability.unavailable(self.state.player(), &content) {
            let refusal = self.unavailable_msg(why);
            self.say(refusal);
            return Spent::Nothing;
        }
        if !self.can_loose_here() {
            return Spent::Nothing;
        }
        let paid = match song.cost {
            Some(SongCost::Resource(cost)) => {
                self.spend_resource(player, cost.resource, cost.amount, events)
            }
            Some(SongCost::Mana(mana)) => self.spend_mana(player, mana),
            None => true,
        };
        if !paid {
            self.say(msg::classes::TOO_LITTLE_TO_SING);
            return Spent::Nothing;
        }
        let price = self.price_of(player, ActionKind::Song);
        let me = self.state.player();
        let music = me.skill_effect(&content, Effect::SongDegrees);
        let degrees = song.severity + u16::try_from(music.max(0)).unwrap_or(0);
        let craft = me.skill_effect(&content, Effect::SongCraft);
        // Who hears a song on its hearers: the noise it makes, asked before it is made.
        let heard = match song.on {
            SongOn::Singer => Vec::new(),
            SongOn::Hearers => {
                let phrase = content.song_phrase(&content.songs().get(id).id);
                self.say(Msg::new(msg::classes::SING_A).role("song", phrase));
                self.heard_by(Act::Sing)
            }
        };
        self.make_noise(player, Act::Sing);
        match (song.on, song.check) {
            (SongOn::Singer, _) => {
                self.afflict(player, song.status, degrees, Some(player), events);
            }
            (SongOn::Hearers, Some((stat, difficulty))) => {
                for id in heard {
                    if self.stance(player, id) == Stance::Hostile {
                        let against = difficulty + craft;
                        self.lull(id, stat, against, song.status, degrees, events);
                    }
                }
            }
            // The loader refuses a song on its hearers without a check.
            (SongOn::Hearers, None) => {}
        }
        self.train_stat(StatUse::Inspired);
        if self.trains(Use::Song) {
            self.train(Use::Song);
        }
        Spent::Turn(price)
    }

    /// The player holds every alternative resource a song they may sing is paid in, from now on
    /// (at its start; one held already is left as it is): Inspire's Inspiration comes with
    /// Inspire. Called after every action and as a run begins, so whatever trained Music (a
    /// class, a background, a level's roll) brings the pool with the song.
    pub(in crate::world) fn hold_song_pools(&mut self) {
        let content = self.content.clone();
        let level = self.player_level();
        let me = self.state.player();
        let pools: Vec<_> = (content.songs().iter())
            .filter_map(|(id, _)| me.song(&content, id))
            .filter_map(|song| match song.cost {
                Some(SongCost::Resource(cost)) => Some(cost.resource),
                _ => None,
            })
            .filter(|&r| me.resources.get(r).is_none())
            .collect();
        if !pools.is_empty() {
            hold(&content, self.player_mut(), &pools, level);
        }
    }

    /// Hearer `id` checks `stat` against a song of `difficulty`, two gameplay draws: its
    /// modifier and its talents' checks of that stat. Failed, it suffers `degrees` of `status`,
    /// caused by the player; the player is told how it took the song if they see it.
    fn lull(
        &mut self,
        id: ActorId,
        stat: Stat,
        difficulty: i32,
        status: StatusId,
        degrees: u16,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let Some(them) = self.state.actors.get(&id) else {
            return;
        };
        let will = them.check_modifier(&content, stat);
        let seen = self.perception.sees_actors_at(them.pos);
        let who = self.called_phrase(them);
        let falls = !check::check(&mut draw!(self, "song/lull/{}", them.key), will, difficulty);
        if falls {
            let player = self.state.player;
            self.afflict(id, status, degrees, Some(player), events);
        }
        if seen {
            let line = if falls {
                msg::classes::EYES_GROW_HEAVY
            } else {
                msg::classes::SHAKES_OFF_SONG
            };
            self.say(Msg::new(line).role("who", who));
        }
    }
}
