//! The screen stack: every modal screen — main menu, new run and character creation,
//! pause, settings, controls, the `?` help, the inventory, the equipment screen and its choice of
//! what goes in a slot, the character screen, the Skills screen, choosing what to pick up,
//! drop, or throw, the abilities menu, and the dialogue screen — lives on one stack, bottom to
//! top.
//!
//! - **Open**: [`Screens::open`] is the one way to open a screen, by [`ScreenName`]: `?` and Esc
//!   in play, screens opening sub-screens, the main menu at startup and after a run, and
//!   `--screen` all go through it. A screen opens on top of the one it was opened from, so
//!   closing it returns there as it was left; [`ScreenAction::Return`] closes several at once
//!   (the character summary going back to a step). Character creation's steps read what was
//!   chosen below them off the stack ([`ScreenStack::draft`]), and so does the choice of what
//!   goes in a slot: its slot is the one selected on the equipment screen beneath it.
//! - **Input**: `input::route_keys` is the one reader of key presses. While the stack is not
//!   empty, its top screen gets every press ([`ScreenStack::handle`]) and gameplay none. Back or
//!   Esc closes (pops) the top screen; choices that start, leave, or end a run ([`MenuChoice`])
//!   are applied by [`apply_choice`]. A screen that chooses a gameplay action (what to pick up,
//!   drop, wear, or wield) closes and hands the action to the simulation ([`ScreenAction::Act`]);
//!   the screens beneath stay open and [`refresh`] reads the run again into each of them (the
//!   equipment screen beneath a choice, the dialogue beneath the dialog that bought a ware), so
//!   a screen that becomes the top again shows the run as it is now. Talk
//!   that answers with topics opens the dialogue screen ([`converse`]), and so does each answer
//!   to a topic asked on it.
//! - **Draw**: `ui::draw` clears the UI console, draws the gameplay UI when a run exists, then
//!   the top screen ([`ScreenStack::draw`]).
//!
//! Screens are plain state machines: they take [`Press`]es and answer with a [`ScreenAction`],
//! so they are testable without a window.

use super::abilities_screen::AbilitiesScreen;
use super::almanac::Almanac;
use super::character_screen::CharacterScreen;
use super::characters_screen::CharactersScreen;
use super::chargen_screen::{ChoiceScreen, Draft, Picks, Step, SummaryScreen};
use super::chargen_talents_screen::ChargenTalentsScreen;
use super::controls_screen::ControlsScreen;
use super::craft_pick_screen::{CraftPickScreen, craft_dialog};
use super::credits_screen::CreditsScreen;
use super::describe_screen::DescribeScreen;
use super::dialog_screen::{Dialog, DialogScreen};
use super::dialogue_screen::{DialogueScreen, last_talk};
use super::ending_screen::EndScreen;
use super::equipment_screen::{EquipmentScreen, ItemScreen};
use super::files_screen::FilesScreen;
use super::graveyard_screen::GraveyardScreen;
use super::info_tabs;
use super::level_up_screen::LevelUpScreen;
use super::magic_screen::MagicScreen;
use super::menu::{MainMenu, Press, quit_dialog};
use super::messages_screen::MessagesScreen;
use super::modal::{Keys, ModalScreen, Show};
use super::mods_screen::ModsScreen;
use super::name_screen::NameScreen;
use super::new_run_screen::{self, NewRunScreen};
use super::object_screen::{IdentifyBy, ObjectList, ObjectScreen};
use super::profession_screen::ProfessionScreen;
use super::quest_screen::QuestScreen;
use super::rig_screen::RigScreen;
use super::scribe_screen::ScribeScreen;
use super::settings_screen::SettingsScreen;
use super::sign_screen::SignScreen;
use super::skills_screen::SkillsScreen;
use super::stance_screen::StanceScreen;
use super::story_screen::StoryScreen;
use super::talents_screen::TalentsScreen;
use super::target::{Aim, AimKind};
use super::text::{screens as T, ui, ui_msg};
use crate::cli::Args;
use crate::client::queue::Queue;
use crate::client::watch::{Seen, Tracked};
use crate::game::{Game, GameContent, PlayerAction};
use crate::graveyard::{self, GraveyardStore};
use crate::input::{Bindings, InputMode, dev_keys};
use crate::looks::ParticleLimits;
use crate::render::console::Console;
use crate::save::{Resume, SaveCommand, SaveStore, SavedCharacter};
use crate::settings::keymap::KeymapFile;
use crate::settings::{Multisampling, Settings, SettingsStore};
use ascmearc_simulation::Action;
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::character::CharacterSpec;
use ascmearc_simulation::content::{Content, RecipeId, SlotId};
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::skills::SkillId;
use ascmearc_simulation::world::Conversation;
use clap::ValueEnum;
use std::sync::Arc;

/// The screens that can be opened. Also the values of `--screen`, a dev flag for screenshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ScreenName {
    /// The main menu (no run).
    Main,
    /// The saved characters, from the main menu: resume one, or delete it.
    Characters,
    /// The fallen, from the main menu once anyone has died: the most experienced first.
    Graveyard,
    /// The game's license and the notices of what it ships, from the main menu.
    Credits,
    NewRun,
    /// Character creation, over New run: choose a race.
    Race,
    /// Born under the stars: the birth sign revealed (after the race).
    Sign,
    /// Choose a class (after the birth sign).
    Class,
    /// Choose the talents picked at creation (after the class).
    ChargenTalents,
    /// Type a name (after the class).
    Name,
    /// The character before the run starts: start, or go back to a step.
    Summary,
    Settings,
    /// Where the settings, saves, and logs are, over Settings.
    Files,
    Controls,
    /// The mods in the mods folder, to turn on and order (the main menu, desktop only).
    Mods,
    /// The pause menu over a run (Esc in play).
    Pause,
    /// The controls list over a run, read-only (`?` in play).
    Help,
    /// What the player carries and weighs (`i` in play).
    Inventory,
    /// What the player wears and wields, slot by slot (`e` in play).
    Equipment,
    /// Choose what goes in the slot selected on the equipment screen beneath (a slot's letter
    /// there).
    EquipItem,
    /// What one carried stack is, as the player knows it: the one looked at on the inventory or
    /// the equipment screen beneath (a letter there), else the first.
    Describe,
    /// The player's name, stats, and weight (`@` in play).
    Character,
    /// The player's skills, weapon skills, and fighting styles, with their values (page 4; `A`
    /// in play, or from the character screen).
    Skills,
    /// The Skills screen opened at its Weapons section (`W` in play): no page of its
    /// own, and named `Skills` once open.
    WeaponSkills,
    /// The player's magic (page 5): their mana and the spells known with their rolls. No key of
    /// its own in play.
    Magic,
    /// The player's quests, active and done (`q` in play).
    Quests,
    /// The player's talents, then every other with what it needs (page 7; its own command,
    /// unbound by default).
    Talents,
    /// The player's background story (page 8): its paragraphs. Opened by the app once as a new
    /// run begins (`on_run_start`), and by `--screen story`, as that first-turn screen.
    Story,
    /// The message history (`M` in play): every message the log keeps, the newest at the
    /// bottom. No info page.
    Messages,
    /// Choose what to pick up from the pile here (`,` or `g` where several objects lie).
    PickUp,
    /// The inventory in its drop mode, as `d` in play opens it: choose what to drop.
    /// The inventory's own `D` turns the mode on in place, under this name too while it lasts.
    Drop,
    /// Choose what to throw (`t` in play, with no throwing weapon readied).
    Throw,
    /// Choose what to eat (`E` in play): food lying here, then food in the pack.
    Eat,
    /// Choose a scroll or grimoire to read (`r` in play): a spell scroll is aimed next, the
    /// scroll of identify asks what to read it on, a grimoire whose spell may be learned asks
    /// first, with the chance in words.
    Read,
    /// Choose what to read the scroll of identify on: the unidentified stacks carried. It takes
    /// the place of the read list where that scroll was chosen (as `--screen`, the first stack's
    /// scroll).
    Identify,
    /// Choose what to temper at a forge's anvil (the Temper ability):
    /// the weapons and armour carried.
    Temper,
    /// Choose a wooden weapon to whittle with a knife (the Whittle ability).
    Whittle,
    /// Choose something carried to take apart for its materials (the Salvage ability).
    Salvage,
    /// Choose a damaged thing carried to mend in the field (the craftsperson's Make do and mend,
    /// `world/crafting/make_do.rs`).
    MakeDo,
    /// Choose a loose gem to cut (Jewelcraft's Cut recipe, from its profession's screen).
    Cut,
    /// Choose a scroll to make out unread (the Decipher ability): those of a
    /// type not yet identified.
    Decipher,
    /// Choose what to give a kept beast of the player's for its neck (the Give ability): what fits
    /// a neck, carried.
    Give,
    /// The abilities menu (`a` in play): racial, class, skill, weapon skill, and item
    /// abilities, to choose one to use.
    Abilities,
    /// Choose a spell to write a scroll of (the wizard's Scribe, from the abilities menu): the
    /// spells known, grouped by school, each with its price and time.
    Scribe,
    /// Choose a trap to rig (Rig a trap, from the abilities menu): each rig
    /// with what it takes, greyed with what is lacking; a direction is asked next.
    Rig,
    /// The stance menu (`=` in play): every stance the player knows, one that cannot be
    /// taken now greyed with why.
    Stances,
    /// A profession's recipes (its row in the abilities menu, "Metalcraft…"): grouped by what
    /// they make, each with what it takes, greyed with its reason when it cannot be made now.
    #[value(skip)]
    Profession(SkillId),
    /// The first profession's screen whose recipes the player sees (`--screen profession`), as
    /// [`ScreenName::Profession`].
    #[value(name = "profession")]
    FirstProfession,
    /// The forging wizard of a generic recipe (its row on a profession's screen): one list for
    /// each choice, then the dialog.
    #[value(skip)]
    CraftPick(RecipeId),
    /// The wizard of the first recipe with a choice (`--screen craft-pick`), as
    /// [`ScreenName::CraftPick`].
    #[value(name = "craft-pick")]
    FirstCraftPick,
    /// The dialog that asks to make the recipe of the wizard beneath with its picks, in the
    /// rules' words; it opens from the wizard's last step, so it is no `--screen`.
    #[value(skip)]
    CraftConfirm,
    /// Talking with someone who has topics (`C` next to them): opens by itself when they answer;
    /// as `--screen`, over a run whose last action was such a chat (a replay's last step).
    Dialogue,
    /// The run is over: who died, where, when, and of what. It opens by itself when the player
    /// dies, so it is no `--screen`.
    #[value(skip)]
    Death,
    /// The run is over by an ending (victory or loss): its heading, title, and the epitaph's
    /// facts. It opens by itself when the player leaves by one, so it is no `--screen`.
    #[value(skip)]
    Ending,
    /// A level's choices: skill rolls, then talents. It opens by itself while any are due and
    /// cannot be left until they are made, so it is no `--screen` (a replay that ends with a
    /// choice due opens it).
    #[value(skip)]
    LevelUp,
    /// The dialog (dev: the quit question). Screens and gameplay ask with
    /// [`ScreenAction::Dialog`].
    Dialog,
}

impl ScreenName {
    /// Screens that show something of a run and open only over one: all but the menus, New
    /// run and character creation, the settings, and the dialog (so a new screen of a run, an
    /// item list, needs no line here).
    pub fn needs_run(self) -> bool {
        !matches!(
            self,
            ScreenName::Main
                | ScreenName::Characters
                | ScreenName::Graveyard
                | ScreenName::Credits
                | ScreenName::NewRun
                | ScreenName::Race
                | ScreenName::Sign
                | ScreenName::Class
                | ScreenName::ChargenTalents
                | ScreenName::Name
                | ScreenName::Summary
                | ScreenName::Settings
                | ScreenName::Files
                | ScreenName::Controls
                | ScreenName::Mods
                | ScreenName::Dialog
        )
    }
}

/// A menu choice that starts, leaves, or ends a run; applied by [`apply_choice`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuChoice {
    /// Resume the character played last.
    Continue,
    /// Resume the saved character with this save id (the Characters screen).
    Resume(String),
    /// Delete the saved character with this save id (the Characters screen, after the dialog).
    DeleteCharacter(String),
    NewRun {
        scenario: String,
        seed: Option<u64>,
        /// The character chosen; `None` for the scenario's (content without races or classes).
        character: Option<CharacterSpec>,
        /// The name chosen; `None` for the run's default.
        name: Option<String>,
    },
    /// Pause menu: save the run and return to the main menu.
    SaveToMenu,
    /// Death screen: the run is over (its save already gone); return to the main menu.
    LeaveRun,
    /// Quit the game; from the pause menu, the run is saved first.
    Quit,
    /// The Mods screen's Apply: load the content with these mods, in order (`crate::mods::apply`,
    /// desktop only).
    ApplyMods(Vec<String>),
}

/// What a key press asks for: of a screen, or (only `Open`) of gameplay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenAction {
    /// Nothing more (the press may have changed the screen, the settings, or the bindings).
    Stay,
    /// Close this screen: Back, Esc, Resume.
    Close,
    /// Open a screen on top.
    Open(ScreenName),
    /// Close this screen and open another in its place (an info screen's page number).
    Replace(ScreenName),
    /// Close screens until this one is on top (as it was left).
    Return(ScreenName),
    Choose(MenuChoice),
    /// Ask first: open the dialog with this content, which hands on what the chosen option does
    /// (on top of the screen that asked; a dialog opened by a dialog takes its place).
    Dialog(Box<Dialog>),
    /// Close this screen and apply a gameplay action (what to pick up, drop, wear, or wield).
    Act(Action),
    /// The same, of an action already asked about: it takes a debtor out of a shop unpaid.
    LeaveUnpaid(Action),
    /// Close this screen and aim: a throw of the stack chosen, a scroll read at a cell.
    Aim(AimKind),
    /// Close this dialog and aim again, the cursor where it was.
    AimAgain(Aim),
    /// Close this screen, if one is open, and use an ability (the abilities menu's choice, its
    /// own key, or the quick repeat): it asks for what it needs, then is applied as its action.
    /// The stack remembers it as the ability used last.
    UseAbility(Ability),
}

impl From<MenuChoice> for ScreenAction {
    fn from(choice: MenuChoice) -> Self {
        ScreenAction::Choose(choice)
    }
}

impl From<Action> for ScreenAction {
    fn from(action: Action) -> Self {
        ScreenAction::Act(action)
    }
}

/// What screens may need to know of this launch.
#[derive(Clone, Debug, Default)]
struct Launch {
    /// The saved characters, the one played last first (the main menu offers Continue and
    /// Characters with any); only read for the screens that show them.
    characters: Vec<SavedCharacter>,
    /// The characters who have died (the graveyard's entries, `graveyard.rs`), the most
    /// experienced first; only read for the screens that show them (the main menu offers the
    /// Graveyard with any, the Characters screen counts them).
    fallen: Vec<graveyard::Fallen>,
    /// The departed whose ending was a loss (`graveyard::losses`), the most recent first,
    /// which the Graveyard lists among the fallen; read as the fallen are.
    departed: Vec<graveyard::Departed>,
    /// A developer build or `--dev`: the developer keys work (the controls and the help list
    /// them), and New run has a seed field.
    dev: bool,
    /// Where the controls' Export keys and Import keys go.
    keymap: KeymapFile,
    /// The mods folder and the folders in it (desktop); only read for the Mods screen.
    mods: (
        Option<std::path::PathBuf>,
        Vec<ascmearc_assets::mods::Found>,
    ),
}

/// A modal screen.
#[derive(Debug)]
enum Screen {
    /// The main menu, or the pause menu over a run.
    Menu(MainMenu),
    /// The saved characters.
    Characters(CharactersScreen),
    /// The fallen.
    Graveyard(GraveyardScreen),
    Credits(CreditsScreen),
    NewRun(NewRunScreen),
    /// A step of character creation.
    Choice(ChoiceScreen),
    /// Character creation's talents (boxed: it holds the drafted run).
    ChargenTalents(Box<ChargenTalentsScreen>),
    /// Character creation's reveal of the birth sign.
    Sign(Box<SignScreen>),
    /// Character creation's name.
    Name(NameScreen),
    /// Boxed: it holds the whole character.
    Summary(Box<SummaryScreen>),
    Settings(SettingsScreen),
    Files(FilesScreen),
    Mods(ModsScreen),
    /// The controls screen, or the read-only `?` help.
    Controls(ControlsScreen),
    /// The inventory, or choosing what to pick up or drop.
    Objects(ObjectScreen),
    Equipment(EquipmentScreen),
    /// Choosing what goes in a slot.
    EquipItem(ItemScreen),
    /// What one carried stack is.
    Describe(DescribeScreen),
    Character(Box<CharacterScreen>),
    Skills(SkillsScreen),
    Magic(MagicScreen),
    Quests(QuestScreen),
    Talents(TalentsScreen),
    Story(StoryScreen),
    Messages(MessagesScreen),
    Abilities(AbilitiesScreen),
    /// Choosing the spell of a scroll to write.
    Scribe(ScribeScreen),
    Rig(RigScreen),
    Stances(StanceScreen),
    /// A profession's recipes.
    Profession(ProfessionScreen),
    /// The forging wizard: a generic recipe's choices.
    CraftPick(CraftPickScreen),
    Dialogue(DialogueScreen),
    End(EndScreen),
    LevelUp(LevelUpScreen),
    /// The dialog.
    Dialog(DialogScreen),
}

/// What a screen opening may read off the stack: the slot selected on the equipment screen
/// beneath, if any (the first slot if none), the carried stack looked at on a screen beneath
/// (the first if none), the ability used last, and the recipe and picks of the forging wizard
/// beneath (what its dialog asks about).
#[derive(Clone, Debug, Default)]
struct Beneath {
    slot: Option<SlotId>,
    item: Option<usize>,
    ability: Option<Ability>,
    craft: Option<(RecipeId, Vec<Option<usize>>)>,
}

impl Screen {
    /// Screen `name`; `run` is what the player perceives in the run, if there is one, `draft`
    /// what New run has chosen on the screens below, `beneath` what the stack holds for it (the
    /// slot and the stack selected beneath, the ability used last), `talk` the run's last
    /// conversation, if its last action was talk, and `launch` what this launch has (the saved
    /// characters, the developer keys, where keymaps go).
    fn new(
        name: ScreenName,
        content: &Arc<Content>,
        launch: &Launch,
        run: Option<&PerceptionView<'_>>,
        draft: &Draft,
        beneath: Beneath,
        talk: Option<&Conversation>,
    ) -> Self {
        let choice = |step| Screen::Choice(ChoiceScreen::new(step, content, draft));
        match name {
            ScreenName::Main => {
                // Continue skips a save of another version.
                let last = (launch.characters.iter())
                    .find(|c| c.playable())
                    .map(|c| c.name().to_string());
                let saved = !launch.characters.is_empty();
                let listed = !(launch.fallen.is_empty() && launch.departed.is_empty());
                Screen::Menu(MainMenu::main(last, saved).graveyard(listed))
            }
            ScreenName::Characters => {
                let campaigns = content.campaigns().len() > 1;
                let characters = launch.characters.clone();
                let died = launch.fallen.len();
                let screen = CharactersScreen::new(content, characters, campaigns);
                Screen::Characters(screen.died(died))
            }
            ScreenName::Graveyard => {
                let (fallen, departed) = (&launch.fallen, &launch.departed);
                Screen::Graveyard(GraveyardScreen::new(fallen, departed, content))
            }
            ScreenName::Credits => Screen::Credits(CreditsScreen::new()),
            ScreenName::Pause => Screen::Menu(MainMenu::pause(run.map(Almanac::of))),
            // A release build's new run gets a seed no one chooses; a developer may type one.
            ScreenName::NewRun => {
                let fresh = (!launch.dev).then(new_run_screen::fresh_seed);
                Screen::NewRun(NewRunScreen::new(content, fresh))
            }
            ScreenName::Race => choice(Step::Race),
            ScreenName::Sign => Screen::Sign(Box::new(SignScreen::new(content, draft))),
            ScreenName::Class => choice(Step::Class),
            ScreenName::ChargenTalents => Screen::ChargenTalents(Box::new(
                ChargenTalentsScreen::new(content, draft, draft.remembered.talents.as_deref()),
            )),
            ScreenName::Name => Screen::Name(NameScreen::new(content, draft)),
            ScreenName::Summary => Screen::Summary(Box::new(SummaryScreen::new(content, draft))),
            ScreenName::Settings => Screen::Settings(SettingsScreen::default()),
            ScreenName::Files => Screen::Files(FilesScreen::new(crate::paths::locations())),
            ScreenName::Controls => Screen::Controls(ControlsScreen::new(launch.keymap.clone())),
            ScreenName::Mods => {
                let (folder, found) = launch.mods.clone();
                Screen::Mods(ModsScreen::new(found, folder, content.mods()))
            }
            ScreenName::Help => Screen::Controls(ControlsScreen::help()),
            ScreenName::Dialog => Screen::Dialog(DialogScreen::new(quit_dialog(run.is_some()))),
            name => match run {
                Some(view) => Self::of_run(name, content, view, beneath, talk),
                None => unreachable!("screen {name:?} opens only over a run"),
            },
        }
    }

    /// Screen `name`, one that shows something of the run `view` is of ([`Self::new`]).
    fn of_run(
        name: ScreenName,
        content: &Arc<Content>,
        view: &PerceptionView<'_>,
        beneath: Beneath,
        talk: Option<&Conversation>,
    ) -> Self {
        let Beneath { slot, item, .. } = beneath;
        let objects = |list| Screen::Objects(ObjectScreen::new(list, view));
        match name {
            ScreenName::Equipment => Screen::Equipment(EquipmentScreen::new(view)),
            ScreenName::EquipItem => {
                Screen::EquipItem(ItemScreen::new(view, slot.unwrap_or(SlotId(0))))
            }
            ScreenName::Describe => Screen::Describe(DescribeScreen::new(view, item.unwrap_or(0))),
            ScreenName::Character => Screen::Character(Box::new(CharacterScreen::new(view))),
            ScreenName::Skills => Screen::Skills(SkillsScreen::new(view)),
            ScreenName::WeaponSkills => Screen::Skills(SkillsScreen::at_weapons(view)),
            ScreenName::Magic => Screen::Magic(MagicScreen::new(view)),
            ScreenName::Quests => Screen::Quests(QuestScreen::new(view)),
            ScreenName::Talents => Screen::Talents(TalentsScreen::new(view)),
            ScreenName::Story => Screen::Story(StoryScreen::page(view)),
            ScreenName::Messages => Screen::Messages(MessagesScreen::new(view, content)),
            ScreenName::Drop => Screen::Objects(ObjectScreen::dropping(view)),
            ScreenName::Identify => {
                objects(ObjectList::Identify(IdentifyBy::Scroll(item.unwrap_or(0))))
            }
            ScreenName::Abilities => Screen::Abilities(AbilitiesScreen::new(view, beneath.ability)),
            ScreenName::Scribe => Screen::Scribe(ScribeScreen::new(view)),
            ScreenName::Rig => Screen::Rig(RigScreen::new(view)),
            ScreenName::Stances => Screen::Stances(StanceScreen::new(view)),
            ScreenName::Profession(skill) => {
                Screen::Profession(ProfessionScreen::new(view, Some(skill)))
            }
            ScreenName::FirstProfession => Screen::Profession(ProfessionScreen::new(view, None)),
            ScreenName::CraftPick(recipe) => {
                Screen::CraftPick(CraftPickScreen::new(view, Some(recipe)))
            }
            ScreenName::FirstCraftPick => Screen::CraftPick(CraftPickScreen::new(view, None)),
            ScreenName::CraftConfirm => {
                Screen::Dialog(DialogScreen::new(craft_dialog(view, beneath.craft)))
            }
            ScreenName::Dialogue => Screen::Dialogue(DialogueScreen::new(talk, view)),
            ScreenName::Death => Screen::End(EndScreen::death(view)),
            ScreenName::Ending => Screen::End(EndScreen::ending(view)),
            ScreenName::LevelUp => Screen::LevelUp(LevelUpScreen::new(view)),
            // Every other name is an item list's, one entry of its table (`ObjectList::spec`).
            name => match ObjectList::of_screen(name) {
                Some(list) => objects(list),
                None => unreachable!("screen {name:?} has no list"),
            },
        }
    }

    fn name(&self) -> ScreenName {
        self.modal().name()
    }
}

/// Lists every [`Screen`] variant once: the one dispatch to what each screen does
/// ([`ModalScreen`]).
macro_rules! dispatch {
    ($($variant:ident),* $(,)?) => {
        impl Screen {
            fn modal(&self) -> &dyn ModalScreen {
                match self {
                    $(Screen::$variant(screen) => screen,)*
                }
            }

            fn modal_mut(&mut self) -> &mut dyn ModalScreen {
                match self {
                    $(Screen::$variant(screen) => screen,)*
                }
            }
        }
    };
}

dispatch!(
    Menu,
    Characters,
    Graveyard,
    Credits,
    NewRun,
    Choice,
    ChargenTalents,
    Sign,
    Name,
    Summary,
    Settings,
    Files,
    Mods,
    Controls,
    Objects,
    Equipment,
    EquipItem,
    Describe,
    Character,
    Skills,
    Magic,
    Quests,
    Talents,
    Story,
    Messages,
    Abilities,
    Scribe,
    Rig,
    Stances,
    Profession,
    CraftPick,
    Dialogue,
    End,
    LevelUp,
    Dialog,
);

/// Every open modal screen, bottom to top. While it is not empty, the top screen owns the
/// keyboard: no game time passes.
#[derive(Debug, Default)]
pub struct ScreenStack {
    screens: Vec<Screen>,
    /// Something the player should know, shown by the main or pause menu: why a choice failed,
    /// or that the run was saved. It lasts until the player picks something.
    notice: Option<String>,
    /// Character creation choices made before going back to an earlier step, preselected when
    /// their steps open again.
    picks: Picks,
    /// The UI console's size (columns, rows), if known: item lists page by it, so a letter
    /// names the stack drawn there even before the screen is first drawn.
    console: Option<(u32, u32)>,
    /// The ability used last in this run, which the abilities menu opens on and the quick
    /// repeat uses again.
    last_ability: Option<Ability>,
    /// The multisampling the host's adapter offers, which the settings row steps through
    /// (empty until the host names it: every one).
    multisampling: Vec<Multisampling>,
}

impl ScreenStack {
    pub fn is_empty(&self) -> bool {
        self.screens.is_empty()
    }

    /// The host named its adapter, which offers `multisampling`.
    pub fn offer(&mut self, multisampling: &[Multisampling]) {
        self.multisampling = multisampling.to_vec();
    }

    /// The UI console's size the screens lay out for (the input router keeps it current).
    pub fn console(&self) -> Option<(u32, u32)> {
        self.console
    }

    pub fn set_console(&mut self, size: (u32, u32)) {
        self.console = Some(size);
    }

    /// The open screens, bottom to top.
    #[cfg(test)]
    pub(crate) fn names(&self) -> Vec<ScreenName> {
        self.screens.iter().map(Screen::name).collect()
    }

    /// Closes the top screen, and New run beneath it if it was skipped
    /// ([`NewRunScreen::skips`]): Esc on the race step goes back to the menu.
    pub fn close(&mut self) {
        self.screens.pop();
        if matches!(self.screens.last(), Some(Screen::NewRun(screen)) if screen.skips()) {
            self.screens.pop();
        }
    }

    /// Closes the screen that chose a gameplay action, and the crafting screens it was opened
    /// from: a craft confirmed in the wizard's dialog, a brew's, or a stack chosen on a
    /// profession's list closes every wizard step and the profession's recipes, back to the map.
    pub fn close_acted(&mut self) {
        self.close();
        while matches!(
            self.screens.last(),
            Some(Screen::CraftPick(_) | Screen::Profession(_))
        ) {
            self.screens.pop();
        }
    }

    /// The top screen's name, if any screen is open.
    fn top(&self) -> Option<ScreenName> {
        self.screens.last().map(Screen::name)
    }

    /// Closes screens until `name` is on top; all of them if it is not open.
    pub fn return_to(&mut self, name: ScreenName) {
        while self.screens.last().is_some_and(|s| s.name() != name) {
            self.screens.pop();
        }
    }

    /// Closes every screen.
    fn clear(&mut self) {
        self.screens.clear();
        self.notice = None;
        self.picks = Picks::default();
        self.last_ability = None;
    }

    /// The ability used last in this run, if any.
    pub fn last_ability(&self) -> Option<Ability> {
        self.last_ability
    }

    /// Remembers `ability` as the one used last.
    pub fn remember_ability(&mut self, ability: Ability) {
        self.last_ability = Some(ability);
    }

    /// What New run has chosen so far: the scenario and seed, and each character creation
    /// step's selection, read off the open screens; plus the choices remembered from steps since
    /// left.
    pub fn draft(&self) -> Draft {
        let mut draft = Draft {
            remembered: self.picks.clone(),
            ..Draft::default()
        };
        for screen in &self.screens {
            match screen {
                Screen::NewRun(screen) => draft.scenario = screen.pick(),
                Screen::Choice(screen) => {
                    if let Some(id) = screen.chosen() {
                        draft.chosen.set(screen.step(), id);
                    }
                }
                Screen::Name(screen) => draft.chosen.set(Step::Name, screen.text()),
                Screen::ChargenTalents(screen) => draft.talents = Some(screen.picks().to_vec()),
                _ => {}
            }
        }
        draft
    }

    /// The slot selected on the topmost equipment screen, if one is open: what a choice opened
    /// from it is for.
    fn selected_slot(&self) -> Option<SlotId> {
        self.screens.iter().rev().find_map(|s| match s {
            Screen::Equipment(screen) => Some(screen.selected()),
            _ => None,
        })
    }

    /// The carried stack looked at on the topmost inventory or equipment screen, if any: what a
    /// description opened from it describes; or the scroll of identify chosen on the read list:
    /// what the identify list reads.
    fn craft_chosen(&self) -> Option<(RecipeId, Vec<Option<usize>>)> {
        self.screens.iter().rev().find_map(|s| match s {
            Screen::CraftPick(screen) => screen.chosen(),
            Screen::Profession(screen) => screen.chosen(),
            _ => None,
        })
    }

    /// The carried stack looked at on the topmost inventory or equipment screen, if any: what a
    /// description opened from it describes; or the scroll of identify chosen on the read list:
    /// what the identify list reads.
    fn looked_item(&self) -> Option<usize> {
        self.screens.iter().rev().find_map(|s| match s {
            Screen::Objects(screen)
                if matches!(screen.list(), ObjectList::Inventory | ObjectList::Read) =>
            {
                screen.looked()
            }
            Screen::Equipment(screen) => screen.selected_item(),
            _ => None,
        })
    }

    /// Shows what an import from the browser's file picker did on the controls screen, if it
    /// is open.
    pub(super) fn keymap_imported(&mut self, lines: Vec<String>) {
        for screen in &mut self.screens {
            if let Screen::Controls(screen) = screen {
                screen.imported(lines.clone());
            }
        }
    }

    /// Whether an object list is open: one left open beneath a dialog that acted names stacks
    /// by position until [`refresh`] reads the run again after the action.
    pub fn shows_objects(&self) -> bool {
        (self.screens.iter()).any(|s| matches!(s, Screen::Objects(_)))
    }

    /// Reads the run again into every open screen ([`ModalScreen::refresh`]), so the one the
    /// player comes back to shows the run as it is now: the equipment screen beneath a
    /// choice that was just done, the dialogue beneath the dialog that bought the pedlar's
    /// ware, and any object list, which names stacks by position (the read list beneath the
    /// dialog that reads a grimoire: a scroll used up moves the stacks after it).
    fn refresh(&mut self, view: &PerceptionView<'_>, talk: Option<&Conversation>) {
        for screen in &mut self.screens {
            screen.modal_mut().refresh(view, talk);
        }
    }

    /// Whether the top screen asks to read the run again after a press (the forging wizard's
    /// later steps follow its picks: [`CraftPickScreen::reread`]).
    pub fn is_stale(&self) -> bool {
        matches!(self.screens.last(), Some(Screen::CraftPick(s)) if s.is_stale())
    }

    /// Reads the run again into the top screen when it asks ([`Self::is_stale`]).
    pub fn reread(&mut self, view: &PerceptionView<'_>) {
        if let Some(Screen::CraftPick(screen)) = self.screens.last_mut() {
            screen.reread(view);
        }
    }

    /// Applies one key press to the top screen; settings and bindings change in place. A held
    /// key's repeats only move and type ([`Press::heeded`]), so no screen but Settings, whose
    /// Left and Right change a value, reads [`Press::repeat`] itself.
    pub fn handle(
        &mut self,
        press: &Press,
        settings: &mut Settings,
        bindings: &mut Bindings,
        limits: &ParticleLimits,
    ) -> ScreenAction {
        let types = match self.screens.last() {
            Some(Screen::Name(_)) => true,
            Some(Screen::NewRun(screen)) => screen.types(),
            _ => false,
        };
        let Some(press) = press.heeded(types) else {
            return ScreenAction::Stay;
        };
        let press = &press;
        if !press.repeat
            && let Some(screen) = self.screens.last()
            && info_tabs::is_page(screen.name())
            && !matches!(screen, Screen::Story(story) if story.is_opening())
            && let Some(action) = info_tabs::switch(screen.name(), press, bindings)
        {
            self.notice = None;
            return action;
        }
        let Some(screen) = self.screens.last_mut() else {
            return ScreenAction::Stay;
        };
        if let Some((cols, rows)) = self.console {
            screen.modal().fit(cols, rows);
        }
        let action = screen.modal_mut().handle(
            press,
            &mut Keys {
                settings,
                bindings,
                multisampling: &self.multisampling,
                limits,
            },
        );
        // Character creation remembers the choices made on a step left forward (or back, for
        // the talents), preselected when it opens again.
        match screen {
            Screen::Choice(screen) => {
                if let (ScreenAction::Open(_), Some(id)) = (&action, screen.chosen()) {
                    self.picks.set(screen.step(), id);
                }
            }
            Screen::ChargenTalents(screen) => {
                if matches!(action, ScreenAction::Open(_) | ScreenAction::Close) {
                    self.picks.talents = Some(screen.picks().to_vec());
                }
            }
            Screen::Name(screen) => {
                if let ScreenAction::Open(_) = action {
                    self.picks.set(Step::Name, screen.text());
                }
            }
            _ => {}
        }
        if action == ScreenAction::Stay {
            return action;
        }
        if press.repeat {
            return ScreenAction::Stay;
        }
        self.notice = None;
        // The dialog is done once it has made a choice (a failed one then shows on the menu) or
        // asked the next question, which takes its place. A gameplay action closes it as usual.
        if matches!(action, ScreenAction::Choose(_) | ScreenAction::Dialog(_))
            && matches!(self.screens.last(), Some(Screen::Dialog(_)))
        {
            self.screens.pop();
        }
        action
    }

    /// Tells the Mods screen, if open, how its Apply went.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn mods_applied(&mut self, result: Result<Vec<String>, String>) {
        if let Some(Screen::Mods(screen)) = self.screens.last_mut() {
            screen.applied(result);
        }
    }

    /// Shows why a menu choice failed, on the menu it was made from (closing New run).
    fn fail(&mut self, message: String) {
        while self.screens.len() > 1 && !matches!(self.screens.last(), Some(Screen::Menu(_))) {
            self.screens.pop();
        }
        self.notice = Some(message);
    }

    /// Draws the top screen. Each screen is a panel at least as large as the menu it was opened
    /// from, so the screens below would not show anyway.
    pub fn draw(
        &self,
        console: &mut Console,
        settings: &Settings,
        bindings: &Bindings,
        limits: &ParticleLimits,
    ) {
        if let Some(screen) = self.screens.last() {
            let show = Show {
                settings,
                bindings,
                multisampling: &self.multisampling,
                limits,
                clock: settings.clock,
                notice: self.notice.as_deref(),
            };
            screen.modal().draw(console, &show);
        }
    }

    /// Whether the death screen is open.
    pub(crate) fn shows_death(&self) -> bool {
        (self.screens.iter()).any(|s| s.name() == ScreenName::Death)
    }

    /// Whether a screen of the run's end is open: the death screen or the end screen (no
    /// message line or status bar behind it, the panel frosted).
    pub(crate) fn shows_end(&self) -> bool {
        (self.screens.iter()).any(|s| matches!(s, Screen::End(_)))
    }

    /// Whether a dialog that must be answered is open (an overworld encounter's).
    pub(super) fn asks_required(&self) -> bool {
        (self.screens.iter()).any(|s| matches!(s, Screen::Dialog(d) if d.must_answer()))
    }
}

/// The screen stack, with what opening a screen needs.
pub struct Screens<'a> {
    pub stack: &'a mut Tracked<ScreenStack>,
    content: &'a GameContent,
    store: &'a SaveStore,
    settings: &'a SettingsStore,
    graveyard: &'a GraveyardStore,
    args: &'a Args,
    /// The run, for screens that show what the player perceives (the inventory, a pile, the
    /// character screen).
    game: Option<&'a Tracked<Game>>,
}

impl<'a> Screens<'a> {
    /// The client's screen stack with what opening a screen reads: the content, the saves,
    /// the settings' store, the graveyard, the command line, and the run, if any.
    pub fn new(
        stack: &'a mut Tracked<ScreenStack>,
        content: &'a GameContent,
        store: &'a SaveStore,
        settings: &'a SettingsStore,
        graveyard: &'a GraveyardStore,
        args: &'a Args,
        game: Option<&'a Tracked<Game>>,
    ) -> Self {
        Self {
            stack,
            content,
            store,
            settings,
            graveyard,
            args,
            game,
        }
    }

    /// The run, if one is in progress.
    pub fn game(&self) -> Option<&'a Tracked<Game>> {
        self.game
    }

    pub fn content(&self) -> &'a GameContent {
        self.content
    }

    /// Opens the dialog `dialog`.
    pub fn ask(&mut self, dialog: Dialog) {
        self.stack
            .screens
            .push(Screen::Dialog(DialogScreen::new(dialog)));
    }

    /// Opens screen `name` on top of the stack. The one way screens open.
    pub fn open(&mut self, name: ScreenName) {
        let item = self.stack.looked_item();
        self.open_on(name, item);
    }

    /// Opens screen `name` for carried stack `item` (what was looked at or chosen beneath).
    fn open_on(&mut self, name: ScreenName, item: Option<usize>) {
        let view = self.game.as_ref().map(|game| game.world.perception());
        let talk = (self.game.as_ref()).and_then(|game| last_talk(&game.last_outcome));
        let draft = self.stack.draft();
        let beneath = Beneath {
            slot: self.stack.selected_slot(),
            item,
            ability: self.stack.last_ability,
            craft: self.stack.craft_chosen(),
        };
        // Only the screens that show the saved characters read them (a listing of the saves).
        let characters = match name {
            ScreenName::Main | ScreenName::Characters => self.store.characters(),
            _ => Vec::new(),
        };
        let (fallen, departed) = match name {
            ScreenName::Main | ScreenName::Characters | ScreenName::Graveyard => (
                graveyard::by_score(self.graveyard.read()),
                graveyard::losses(self.graveyard.read_departed(), &self.content.0),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let mods = match name {
            ScreenName::Mods => crate::mods::found(self.args),
            _ => (None, Vec::new()),
        };
        #[cfg(target_arch = "wasm32")]
        let mods = (None, Vec::new());
        let launch = Launch {
            characters,
            fallen,
            departed,
            dev: dev_keys(self.args),
            keymap: self.settings.keymap(),
            mods,
        };
        let content = &self.content.0;
        let screen = Screen::new(name, content, &launch, view.as_ref(), &draft, beneath, talk);
        // New run with one scenario to choose (a release build) is skipped: the race step opens
        // over it at once.
        let skipped = matches!(&screen, Screen::NewRun(screen) if screen.skips());
        self.stack.screens.push(screen);
        if skipped {
            self.open_on(ScreenName::Race, item);
        }
    }

    /// Opens the story screen as the run begins ([`StoryScreen::opening`]): not page 8.
    fn open_story(&mut self) {
        let Some(game) = self.game else { return };
        let screen = Screen::Story(StoryScreen::opening(&game.world.perception()));
        self.stack.screens.push(screen);
    }

    /// Opens the identify list for an ability used on a stack the player carries (the Identify
    /// spell or Merchant's eye, chosen in the abilities menu): choosing a stack uses it there.
    pub fn open_identify(&mut self, by: IdentifyBy) {
        let Some(game) = self.game else { return };
        let list = ObjectList::Identify(by);
        let screen = Screen::Objects(ObjectScreen::new(list, &game.world.perception()));
        self.stack.screens.push(screen);
    }

    /// Replaces the top screen with screen `name`: the same stack depth, so closing it returns
    /// to where the one it replaced was opened from. It reads what was looked at or chosen on
    /// the screen it replaces (the scroll of identify chosen on the read list).
    pub fn replace(&mut self, name: ScreenName) {
        let item = self.stack.looked_item();
        self.stack.close();
        self.open_on(name, item);
    }

    /// Opens the main menu afresh, alone, with `notice` (the saved characters may have changed:
    /// one deleted, or kept as unusable), and on it the Characters screen when `characters` and
    /// any are left.
    fn back_to_main(&mut self, notice: Option<String>, characters: bool) {
        self.stack.clear();
        self.open(ScreenName::Main);
        self.stack.notice = notice;
        if characters && !self.store.characters().is_empty() {
            self.open(ScreenName::Characters);
        }
    }
}

/// Shows the screens that stay open while the run changes (the equipment screen beneath a
/// choice that was just done, an object list or the dialogue beneath a dialog that acted) the
/// run as it is now: a screen that becomes the top again never shows it as it was. A change of
/// the settings rebuilds them too, so what a screen built when it opened (what was said in a
/// conversation) reads in the language chosen.
pub(crate) fn refresh(
    game: &Tracked<Game>,
    settings: &Tracked<Settings>,
    stack: &mut Tracked<ScreenStack>,
    watch: &mut [Seen; 2],
) {
    let run_changed = watch[0].changed(game.revision());
    let settings_changed = watch[1].changed(settings.revision());
    if (run_changed || settings_changed) && !stack.is_empty() {
        stack.refresh(&game.world.perception(), last_talk(&game.last_outcome));
    }
}

/// Opens the dialogue screen when the player's action this frame was talk that answered with
/// topics: a chat with someone who has them, or a topic asked on the dialogue screen (which
/// closed to ask). Only then, so a run changed for other reasons never reopens it.
pub(crate) fn converse(actions: &Queue<PlayerAction>, screens: &mut Screens) {
    let Some(game) = screens.game() else { return };
    if actions.is_empty() || !screens.stack.is_empty() {
        return;
    }
    // An answer to a topic shows there even when nothing is left to ask (a quest handed in to
    // someone with no other topics).
    let shown = |talk: &Conversation| !talk.topics.is_empty() || talk.asked.is_some();
    if last_talk(&game.last_outcome).is_some_and(shown) {
        screens.open(ScreenName::Dialogue);
    }
}

/// Opens the description screen of the stack the player's action this frame identified with the
/// Identify spell or the scroll of identify and learned something of (`Event::Identified` of the core).
pub(crate) fn show_identified(actions: &Queue<PlayerAction>, screens: &mut Screens) {
    let Some(game) = screens.game() else { return };
    if actions.is_empty() || !screens.stack.is_empty() {
        return;
    }
    let identified = (game.last_outcome.events.iter()).find_map(|e| match e {
        ascmearc_simulation::action::Event::Identified { item } => Some(*item),
        _ => None,
    });
    if let Some(item) = identified {
        screens.open_on(ScreenName::Describe, Some(item));
    }
}

/// Opens the screens the command line asks for (see [`startup_screens`]), the main menu with
/// `notice`: what it tells as the game starts, if anything (the mods turned on that could not
/// be used, `game::load_content`).
pub(crate) fn open_startup_screens(screens: &mut Screens, notice: Option<&str>) {
    for name in startup_screens(screens.args.screen, screens.game.is_some()) {
        // A skipped New run has opened the race step already.
        if screens.stack.top() == Some(name) {
            continue;
        }
        // `--screen story` is the screen as the run begins, not page 8.
        if name == ScreenName::Story {
            screens.open_story();
        } else {
            screens.open(name);
        }
        if name == ScreenName::Main {
            screens.stack.notice = notice.map(String::from);
        }
    }
}

/// The screens open at startup, bottom to top: the main menu when there is no run, and
/// `--screen` over the main menu or the run. In a run, settings and controls are reached from
/// the pause menu, so they open over it; character creation's steps open over New run and the
/// steps before them, each with its preselection.
fn startup_screens(screen: Option<ScreenName>, in_run: bool) -> Vec<ScreenName> {
    use ScreenName::*;
    let creation = [Race, Sign, Class, ChargenTalents, Name, Summary];
    match (in_run, screen) {
        (false, Some(s)) if creation.contains(&s) => {
            let steps = creation.iter().take_while(|&&c| c != s);
            [Main, NewRun]
                .into_iter()
                .chain(steps.copied())
                .chain([s])
                .collect()
        }
        (
            false,
            Some(
                s @ (Characters | Graveyard | Credits | NewRun | Settings | Controls | Mods
                | Dialog),
            ),
        ) => {
            vec![Main, s]
        }
        (false, Some(Files)) => vec![Main, Settings, Files],
        (false, _) => vec![Main],
        (true, Some(s @ (Settings | Controls | Dialog))) => vec![Pause, s],
        (true, Some(Files)) => vec![Pause, Settings, Files],
        (true, Some(EquipItem)) => vec![Equipment, EquipItem],
        (true, Some(Describe)) => vec![Inventory, Describe],
        (true, Some(s)) if s.needs_run() => vec![s],
        (true, _) => Vec::new(),
    }
}

/// Opens the story screen once as a new run begins: over its
/// first turn, before any input, when the run was made here ([`Game::story_due`]: New run's
/// Start, or a windowed start that makes a run; never Continue, Resume, `--capture`, or
/// `--replay`), nothing else is open (`--screen` opened its own), and the character has a story.
/// Nothing is saved of it: a run resumed reads it on page 8.
pub(crate) fn on_run_start(screens: &mut Screens, watch: &mut Seen) {
    let Some(game) = screens.game() else { return };
    let new_run = watch.changed(game.made());
    if !new_run || !game.story_due || !screens.stack.is_empty() {
        return;
    }
    if !game.world.run_over() && !game.world.perception().story().is_empty() {
        screens.open_story();
    }
}

/// What the frame's menu choices did, for the client to act on once they are all read
/// ([`apply_choice`]).
#[derive(Default)]
pub struct Chosen {
    /// Quit from the main menu: the process ends (`Frame::quit`).
    pub quit: bool,
    /// The run was left: nothing of it stays, on screen or in the client (`Client::leave_run`).
    pub left: bool,
    /// The run to play from here on: one started or resumed.
    pub run: Option<Game>,
}

/// When the run has ended, in death or by an ending (`World::ending`): that character's save,
/// summary, and snapshot are deleted (permadeath), and no other character's; the character goes
/// into the graveyard (`graveyard.rs`: the dead buried, the others departed); and the screen of
/// the run's end opens over the run as it ended, in place of whatever screen was open. Once.
/// There is no "keep playing".
pub(crate) fn on_end(screens: &mut Screens, watch: &mut Seen) {
    let Some(game) = screens.game() else { return };
    let run_changed = watch.changed(game.revision());
    let world = &game.world;
    let died = world.death().is_some();
    if !run_changed || !(died || world.ending().is_some()) || screens.stack.shows_end() {
        return;
    }
    if let Err(e) = screens.store.delete_character(&game.save_id) {
        tracing::warn!("{e}");
    }
    let when = crate::save::now();
    // Whether the Graveyard lists them: a victory is kept for its own gallery.
    let (written, listed) = if let Some(fallen) = graveyard::Fallen::of_death(world, when) {
        (screens.graveyard.remember(&fallen), true)
    } else if let Some(departed) = graveyard::Departed::of_ending(world, when) {
        let written = screens.graveyard.remember_departed(&departed);
        (written, departed.loss(world.content()))
    } else {
        (Ok(false), false)
    };
    let remembered = written.unwrap_or_else(|e| {
        tracing::warn!("{e}");
        false
    }) && listed;
    screens.stack.clear();
    screens.open(match died {
        true => ScreenName::Death,
        false => ScreenName::Ending,
    });
    if let Some(Screen::End(end)) = screens.stack.screens.last_mut() {
        end.remembered = remembered;
    }
}

/// When a level's choices are due (a level just came, or a run was resumed with them due): the
/// level-up screen opens on top, afresh on what is left (its choices close it to be applied).
/// Nothing is banked, so it opens whenever choices are due; the death screen wins.
pub(crate) fn on_level_up(screens: &mut Screens, watch: &mut Seen) {
    let Some(game) = screens.game() else { return };
    let run_changed = watch.changed(game.revision());
    if !run_changed || game.world.run_over() || screens.stack.shows_end() {
        return;
    }
    if game.world.due().is_none() {
        return;
    }
    if matches!(screens.stack.screens.last(), Some(Screen::LevelUp(_))) {
        screens.stack.close();
    }
    screens.open(ScreenName::LevelUp);
}

/// Applies menu choices: starts or resumes a run, saves and returns to the main menu, or quits.
/// A choice that fails shows why on the menu it was made from.
///
/// The run is as the frame found it until every choice is read: what they did to it, and
/// whether the process ends, is returned for the client to act on.
pub(crate) fn apply_choice(
    choices: &Queue<MenuChoice>,
    screens: &mut Screens,
    mode: &mut Tracked<InputMode>,
    saves: &mut Queue<SaveCommand>,
) -> Chosen {
    let game = screens.game;
    let mut chosen = Chosen::default();
    for choice in choices.read() {
        match choice {
            // From the pause menu: quitting keeps the run.
            MenuChoice::Quit if game.is_some() => {
                saves.write(SaveCommand::SaveAndQuit);
            }
            MenuChoice::Quit => {
                chosen.quit = true;
            }
            MenuChoice::SaveToMenu => {
                let Some(game) = game else { continue };
                match screens.store.save_run(&game.save_id, &game.world) {
                    Ok(()) => {
                        **mode = InputMode::Normal;
                        chosen.left = true;
                        screens.back_to_main(Some(ui(T::GAME_SAVED)), false);
                    }
                    Err(e) => screens.stack.fail(e),
                }
            }
            // The run ended in death: its save is already gone, so nothing is saved.
            MenuChoice::LeaveRun => {
                **mode = InputMode::Normal;
                chosen.left = true;
                screens.back_to_main(None, false);
            }
            MenuChoice::Continue => match screens.store.last_played() {
                Some(last) => resume(&mut chosen, screens, &last.id),
                None => screens.back_to_main(Some(ui(T::NO_SAVED_CHARACTER)), false),
            },
            MenuChoice::Resume(id) => resume(&mut chosen, screens, id),
            // Applied by `crate::mods::apply`.
            MenuChoice::ApplyMods(_) => {}
            MenuChoice::DeleteCharacter(id) => {
                let notice = screens.store.delete_character(id).err();
                screens.back_to_main(notice, true);
            }
            MenuChoice::NewRun {
                scenario,
                seed,
                character,
                name,
            } => {
                let content = screens.content.0.clone();
                let (character, name) = (character.as_ref(), name.as_deref());
                match Game::new_run(content, screens.store, scenario, *seed, character, name) {
                    Ok(mut game) => {
                        // The dead name its statues and gravestones, and the departed stand
                        // on its plinths (`graveyard.rs`).
                        let content = game.world.content();
                        let dead = screens.graveyard.dead(content);
                        let departed = screens.graveyard.departed(content);
                        game.world.set_graveyard(dead, departed);
                        chosen.run = Some(game);
                        screens.stack.clear();
                    }
                    Err(message) => screens.stack.fail(message),
                }
            }
        }
    }
    chosen
}

/// Resumes the saved character `id`. A save that cannot be resumed is kept as unusable and the
/// main menu opens afresh (the list of saved characters without it), saying why.
fn resume(chosen: &mut Chosen, screens: &mut Screens, id: &str) {
    match Game::resumed(screens.store, id, &screens.content.0) {
        Resume::Loaded(world) => {
            chosen.run = Some(Game::from_world(*world, id.to_string()));
            screens.stack.clear();
        }
        Resume::Failed(message) => screens.back_to_main(Some(ui_msg(message)), false),
        Resume::NoSave => screens.back_to_main(Some(ui(T::SAVE_GONE)), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;
    use crate::frontend::ButtonState;
    use crate::frontend::{Key, KeyCode, KeyInput};
    use crate::game::PlayerAction;
    use crate::input::Ask;
    use crate::test_support::CONTENT;
    use crate::ui::menu::{Edit, Nav};
    use ascmearc_simulation::beside::Beside;
    use ascmearc_simulation::{Action, Dir, Pos};
    use clap::Parser;
    use std::sync::Arc;

    /// Steal, asking which way.
    const STEAL_WAY: InputMode = InputMode::Way(Ask::Beside(Beside::Use(Ability::Steal)));

    fn press(stack: &mut ScreenStack, press: Press) -> ScreenAction {
        let (mut s, mut b) = (Settings::default(), Bindings::default());
        stack.handle(&press, &mut s, &mut b, &ParticleLimits::default())
    }

    /// The showcase at its start, standing on the start room's pile (three stacks), having
    /// picked up its first stack.
    fn on_the_pile(content: Arc<Content>) -> ascmearc_simulation::World {
        let mut world = ascmearc_simulation::World::new(content, "showcase", None).expect("run");
        for action in [
            // The lantern put down first, so what is picked up is lettered from a.
            Action::Drop(ascmearc_simulation::Positions::of([0])),
            Action::Move(Dir::SW),
            Action::Move(Dir::SW),
            Action::PickUp(ascmearc_simulation::Positions::of([0])),
        ] {
            world.apply(&action);
        }
        world
    }

    fn stack_of(names: &[ScreenName], has_save: bool) -> ScreenStack {
        let content = CONTENT.clone();
        let world = on_the_pile(content.clone());
        let view = world.perception();
        let mut stack = ScreenStack::default();
        for name in names {
            let run = name.needs_run().then_some(&view);
            let draft = stack.draft();
            let beneath = Beneath {
                slot: stack.selected_slot(),
                item: stack.looked_item(),
                ability: stack.last_ability,
                craft: stack.craft_chosen(),
            };
            let saved = SavedCharacter {
                id: "tamsin-1".into(),
                summary: None,
            };
            let launch = Launch {
                characters: has_save.then_some(saved).into_iter().collect(),
                fallen: Vec::new(),
                departed: Vec::new(),
                dev: true,
                keymap: KeymapFile::Nowhere,
                mods: (None, Vec::new()),
            };
            let screen = Screen::new(*name, &content, &launch, run, &draft, beneath, None);
            stack.screens.push(screen);
        }
        stack
    }

    /// `docs/dev/cli.md` lists every `--screen` value by hand: each written as code, a
    /// backtick and the name with no more of a name after it.
    #[test]
    fn every_screen_name_is_in_the_cli_doc() {
        let doc = include_str!("../../../../docs/dev/cli.md");
        let missing: Vec<_> = ScreenName::value_variants()
            .iter()
            .filter_map(|s| s.to_possible_value())
            .map(|v| v.get_name().to_string())
            .filter(|name| {
                !doc.match_indices(&format!("`{name}")).any(|(at, m)| {
                    doc[at + m.len()..]
                        .chars()
                        .next()
                        .is_some_and(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                })
            })
            .collect();
        assert!(
            missing.is_empty(),
            "docs/dev/cli.md lacks the screens {missing:?}"
        );
    }

    #[test]
    fn screens_push_and_pop() {
        use ScreenName::*;
        let mut stack = stack_of(&[Pause], false);
        assert_eq!(stack.names(), [Pause]);
        assert_eq!(press(&mut stack, Press::nav(Nav::Down)), ScreenAction::Stay);
        assert_eq!(
            press(&mut stack, Press::nav(Nav::Enter)),
            ScreenAction::Open(Settings)
        );
        stack.screens.push(Screen::new(
            Settings,
            &CONTENT,
            &Launch::default(),
            None,
            &Draft::default(),
            Beneath::default(),
            None,
        ));
        assert_eq!(stack.names(), [Pause, Settings]);
        assert_eq!(
            press(&mut stack, Press::nav(Nav::Back)),
            ScreenAction::Close
        );
        stack.close();
        assert_eq!(stack.names(), [Pause]);
        // The pause menu is as it was left: on the Settings row.
        assert_eq!(
            press(&mut stack, Press::nav(Nav::Enter)),
            ScreenAction::Open(Settings)
        );
        stack.close();
        assert!(stack.is_empty());
    }

    #[test]
    fn repeats_never_open_close_or_choose() {
        let mut stack = stack_of(&[ScreenName::Pause], false);
        let held = |nav| Press {
            repeat: true,
            ..Press::nav(nav)
        };
        assert_eq!(press(&mut stack, held(Nav::Back)), ScreenAction::Stay);
        assert_eq!(press(&mut stack, held(Nav::Enter)), ScreenAction::Stay);
        assert_eq!(press(&mut stack, held(Nav::Down)), ScreenAction::Stay);
        assert_eq!(
            press(&mut stack, Press::nav(Nav::Enter)),
            ScreenAction::Open(ScreenName::Settings)
        );
    }

    /// On any screen a held key goes on moving the cursor, and in a text field typing and
    /// erasing; it chooses, marks, and toggles nothing.
    #[test]
    fn repeats_only_move_and_type() {
        let mut stacks: Vec<ScreenStack> = (ScreenName::value_variants().iter())
            .map(|name| stack_of(&[*name], false))
            .collect();
        // Creation's talents, from a draft; the forging wizard, beside the anvil.
        use ScreenName::{ChargenTalents, Class, NewRun, Race, Sign};
        stacks.push(stack_of(
            &[NewRun, Race, Sign, Class, ChargenTalents],
            false,
        ));
        let mut world =
            ascmearc_simulation::World::new(CONTENT.clone(), "forge", None).expect("run");
        for action in ascmearc_simulation::action::parse_actions("move:E pickup").expect("actions")
        {
            world.apply(&action);
        }
        let mut forge = ScreenStack::default();
        let sword = CONTENT.recipes().id("short_sword");
        let wizard = CraftPickScreen::new(&world.perception(), sword);
        forge.screens.push(Screen::CraftPick(wizard));
        stacks.push(forge);

        let after = |stack: &mut ScreenStack, press: Press| {
            let (mut s, mut b) = (Settings::default(), Bindings::default());
            let press = Press {
                repeat: true,
                ..press
            };
            let action = stack.handle(&press, &mut s, &mut b, &ParticleLimits::default());
            assert_eq!(action, ScreenAction::Stay);
            (format!("{stack:?}"), s, b.0)
        };
        let mut wrong = Vec::new();
        for stack in &mut stacks {
            let name = stack.top();
            let before = after(stack, Press::nav(Nav::Other));
            let types = matches!(name, Some(ScreenName::Name | ScreenName::NewRun));
            let mut held = vec![
                Press::nav(Nav::Enter),
                Press::nav(Nav::Back),
                Press::nav(Nav::Mark),
                Press::edit(Edit::Confirm),
                Press::edit(Edit::Back),
                Press::edit(Edit::Random),
            ];
            if !types {
                held.push(Press::nav(Nav::Erase));
                held.push(Press {
                    nav: Nav::MarkAll,
                    ..Press::typed(',')
                });
                held.extend("abc-DA".chars().map(Press::typed));
            }
            for press in held {
                if after(stack, press.clone()) != before {
                    wrong.push((name, press.nav, press.edit, press.text));
                    break;
                }
            }
            if types {
                let before = after(stack, Press::nav(Nav::Other));
                assert!(after(stack, Press::typed('b')) != before, "{name:?} types");
                let erase = Press {
                    nav: Nav::Erase,
                    ..Press::edit(Edit::Erase)
                };
                assert!(after(stack, erase) == before, "{name:?} erases");
            }
        }
        assert_eq!(wrong, []);
        let forge = stacks.last_mut().expect("the forge");
        let before = after(forge, Press::nav(Nav::Other));
        assert!(
            after(forge, Press::nav(Nav::Down)) != before,
            "the cursor moves"
        );
    }

    #[test]
    fn a_failed_choice_returns_to_the_menu_with_a_notice() {
        use ScreenName::*;
        let mut stack = stack_of(&[Main, NewRun], true);
        stack.fail("Could not start.".into());
        assert_eq!(stack.names(), [Main]);
        assert_eq!(stack.notice.as_deref(), Some("Could not start."));
        // Picking something clears the notice.
        assert_eq!(
            press(&mut stack, Press::nav(Nav::Enter)),
            ScreenAction::Choose(MenuChoice::Continue)
        );
        assert_eq!(stack.notice, None);
    }

    #[test]
    fn startup_screens_follow_the_command_line() {
        use ScreenName::*;
        assert_eq!(startup_screens(None, false), [Main]);
        assert_eq!(startup_screens(Some(Controls), false), [Main, Controls]);
        assert_eq!(startup_screens(None, true), []);
        assert_eq!(startup_screens(Some(Pause), true), [Pause]);
        assert_eq!(startup_screens(Some(Help), true), [Help]);
        assert_eq!(startup_screens(Some(Settings), true), [Pause, Settings]);
        assert_eq!(startup_screens(Some(Inventory), true), [Inventory]);
        assert_eq!(startup_screens(Some(Character), true), [Character]);
        assert_eq!(startup_screens(Some(Character), false), [Main]);
        assert_eq!(startup_screens(Some(WeaponSkills), true), [WeaponSkills]);
        assert_eq!(startup_screens(Some(WeaponSkills), false), [Main]);
        assert_eq!(startup_screens(Some(PickUp), true), [PickUp]);
        assert_eq!(startup_screens(Some(Equipment), true), [Equipment]);
        assert_eq!(
            startup_screens(Some(EquipItem), true),
            [Equipment, EquipItem]
        );
        assert_eq!(startup_screens(Some(EquipItem), false), [Main]);
        assert_eq!(startup_screens(Some(Describe), true), [Inventory, Describe]);
        assert_eq!(startup_screens(Some(Drop), false), [Main]);
        assert_eq!(startup_screens(Some(Dialogue), true), [Dialogue]);
        assert_eq!(startup_screens(Some(Dialogue), false), [Main]);
        assert_eq!(startup_screens(Some(Race), false), [Main, NewRun, Race]);
        assert_eq!(
            startup_screens(Some(Sign), false),
            [Main, NewRun, Race, Sign]
        );
        assert_eq!(
            startup_screens(Some(Class), false),
            [Main, NewRun, Race, Sign, Class]
        );
        assert_eq!(
            startup_screens(Some(Name), false),
            [Main, NewRun, Race, Sign, Class, ChargenTalents, Name]
        );
        assert_eq!(
            startup_screens(Some(Summary), false),
            [
                Main,
                NewRun,
                Race,
                Sign,
                Class,
                ChargenTalents,
                Name,
                Summary
            ]
        );
        assert_eq!(startup_screens(Some(Characters), false), [Main, Characters]);
        assert_eq!(startup_screens(Some(Characters), true), []);
        assert_eq!(startup_screens(Some(Graveyard), false), [Main, Graveyard]);
    }

    #[test]
    fn every_screen_draws_in_a_small_console() {
        let settings = Settings::default();
        let bindings = Bindings::default();
        for name in ScreenName::value_variants() {
            let mut stack = stack_of(&[*name], true);
            stack.notice = Some("A notice long enough to wrap onto a second line of text.".into());
            for (cols, rows) in [(80, 30), (40, 12), (5, 3), (0, 0)] {
                let mut console = Console::default();
                console.resize(cols, rows);
                stack.draw(
                    &mut console,
                    &settings,
                    &bindings,
                    &ParticleLimits::default(),
                );
            }
        }
    }

    // The input router in an app: the one reader of key presses, for the top screen or gameplay.

    fn key(code: KeyCode, text: &str) -> KeyInput {
        KeyInput {
            key_code: code,
            logical_key: if text.is_empty() {
                Key::Unidentified
            } else {
                Key::Character(text.into())
            },
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
        }
    }

    const ESC: (KeyCode, &str) = (KeyCode::Escape, "");
    const DOWN: (KeyCode, &str) = (KeyCode::ArrowDown, "");
    const ENTER: (KeyCode, &str) = (KeyCode::Enter, "");
    const HELP: (KeyCode, &str) = (KeyCode::Slash, "?");
    const WAIT: (KeyCode, &str) = (KeyCode::KeyS, "s");
    // Directions on the numpad, ADOM's movement keys.
    const NORTH: (KeyCode, &str) = (KeyCode::Numpad8, "8");
    const EAST: (KeyCode, &str) = (KeyCode::Numpad6, "6");
    const KICK: (KeyCode, &str) = (KeyCode::KeyK, "k");
    const WEST: (KeyCode, &str) = (KeyCode::Numpad4, "4");

    /// An app with the router and the screen systems, on the main menu or in a run.
    fn app(run: bool) -> App {
        let content = CONTENT.clone();
        let game = run.then(|| {
            let world =
                ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
            Game::from_world(world, "tamsin-1".into())
        });
        app_with(content, game)
    }

    /// A client with the router and the menu's choices applied each frame, in `game` or on
    /// the main menu.
    fn app_with(content: Arc<Content>, game: Option<Game>) -> App {
        let args = Args::parse_from(["ascmearc", "--capture", "unused.png"]);
        App::new(Client::for_test(&args, content, game))
    }

    /// A client and the frame a test runs it through: the keys are routed, the menu's choices
    /// applied, and then the steps the test adds (`then`), in order. The frame's actions are
    /// counted, and applied only where a test adds [`Client::apply_actions`].
    struct App {
        client: Client,
        /// The UI console's size, where a test has one.
        console: Option<(u32, u32)>,
        then: Vec<fn(&mut Client)>,
        /// Player actions seen so far.
        actions: Vec<Action>,
        /// The main menu's Quit was chosen.
        quit: bool,
    }

    impl App {
        /// On the main menu when the client has no run.
        fn new(mut client: Client) -> Self {
            if client.run().is_none() {
                client.open_startup_screens();
            }
            Self {
                client,
                console: None,
                then: Vec::new(),
                actions: Vec::new(),
                quit: false,
            }
        }

        /// Runs one frame.
        fn update(&mut self) {
            self.client.begin();
            self.client.route_keys(self.console);
            self.quit |= self.client.apply_choice().quit;
            (self.actions).extend(self.client.actions().read().map(|a| a.0.clone()));
            for step in &self.then {
                step(&mut self.client);
            }
        }

        fn mode(&self) -> &InputMode {
            self.client.mode()
        }

        fn game(&self) -> &Tracked<Game> {
            self.client.run().expect("a run")
        }
    }

    /// Applies the frame's actions one by one, whatever they would ask first.
    fn apply_each(client: &mut Client) {
        let actions: Vec<PlayerAction> = client.actions().read().cloned().collect();
        let game = client.run_mut().expect("a run");
        for PlayerAction(action) in &actions {
            game.apply(action);
        }
    }

    /// Sends `keys` within one frame and runs it.
    fn frame(app: &mut App, keys: &[(KeyCode, &str)]) {
        for (code, text) in keys {
            app.client.key(key(*code, text));
        }
        app.update();
    }

    fn names(app: &App) -> Vec<ScreenName> {
        app.client.screens().names()
    }

    fn actions(app: &App) -> Vec<Action> {
        app.actions.clone()
    }

    #[test]
    fn esc_opens_pause_and_esc_returns_to_the_game() {
        let mut app = app(true);
        frame(&mut app, &[ESC]);
        assert_eq!(names(&app), [ScreenName::Pause]);
        // Messages can stay readable for two frames: the opening press must not also close it.
        for _ in 0..3 {
            frame(&mut app, &[]);
            assert_eq!(names(&app), [ScreenName::Pause]);
        }
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        frame(&mut app, &[]);
        assert!(
            names(&app).is_empty(),
            "the closing press does not reopen it"
        );
        frame(&mut app, &[WAIT]);
        assert_eq!(actions(&app), [Action::Wait]);
    }

    #[test]
    fn help_opens_on_question_mark_and_closes_on_it_or_esc() {
        let mut app = app(true);
        frame(&mut app, &[HELP]);
        assert_eq!(names(&app), [ScreenName::Help]);
        frame(&mut app, &[]);
        assert_eq!(names(&app), [ScreenName::Help]);
        frame(&mut app, &[HELP]);
        assert!(names(&app).is_empty());
        frame(&mut app, &[HELP]);
        assert_eq!(names(&app), [ScreenName::Help]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        frame(&mut app, &[]);
        assert!(
            names(&app).is_empty(),
            "Esc that closed help is not a pause"
        );
        assert!(actions(&app).is_empty());
    }

    #[test]
    fn a_second_step_in_one_frame_waits_for_the_first() {
        // Two below the arrow trap at the west end of the trap hall's proving row.
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "traps", None).expect("run");
        let walk = "goto:16,4";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        assert_eq!(world.player_pos(), Pos::new(16, 4));
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        app.then.push(Client::apply_actions);
        let at = |app: &App| app.game().world.player_pos();
        // A held key's repeat on a slow frame: both steps are read before either is applied, so
        // the second was asked about from the cell before. Applied, it asks again from
        // where the first left the player, and stops short of the trap; the next press asks.
        let repeat = KeyInput {
            repeat: true,
            ..key(NORTH.0, NORTH.1)
        };
        app.client.key(key(NORTH.0, NORTH.1));
        app.client.key(repeat);
        app.update();
        assert_eq!(at(&app), Pos::new(16, 3), "one step, not onto the trap");
        assert!(names(&app).is_empty());
        frame(&mut app, &[NORTH]);
        assert_eq!(at(&app), Pos::new(16, 3));
        assert_eq!(
            names(&app),
            [ScreenName::Dialog],
            "really step onto the trap?"
        );
    }

    #[test]
    fn presses_go_to_the_top_screen_only() {
        let mut app = app(true);
        // Presses in the frame after Esc already go to the pause menu: Down, Enter opens
        // Settings, and the wait never reaches gameplay.
        frame(&mut app, &[ESC, DOWN, ENTER, WAIT]);
        assert_eq!(names(&app), [ScreenName::Pause, ScreenName::Settings]);
        // Down moves the settings selection only; Esc returns to the pause menu as it was left.
        frame(&mut app, &[DOWN, WAIT, (KeyCode::KeyJ, "j"), ESC]);
        assert_eq!(names(&app), [ScreenName::Pause]);
        frame(&mut app, &[ENTER]);
        assert_eq!(names(&app), [ScreenName::Pause, ScreenName::Settings]);
        assert!(actions(&app).is_empty(), "gameplay saw no presses");
        // Esc twice is back in play, where the wait is a turn.
        frame(&mut app, &[ESC, ESC, WAIT]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app), [Action::Wait]);
        assert_eq!(app.mode(), &InputMode::Normal);
    }

    #[test]
    fn prompts_stay_gameplay_input() {
        let mut app = app(true);
        // The direction prompt (Kick's, which always asks): Esc cancels it rather than pausing.
        frame(&mut app, &[KICK]);
        assert!(matches!(app.mode(), InputMode::Way(_)));
        frame(&mut app, &[ESC]);
        assert_eq!(app.mode(), &InputMode::Normal);
        assert!(names(&app).is_empty());
        frame(&mut app, &[KICK, NORTH]);
        assert_eq!(actions(&app), [Action::Kick(Dir::N)]);
        // Look mode: Esc leaves it, `?` does nothing there.
        frame(&mut app, &[(KeyCode::KeyL, "l"), HELP]);
        assert!(matches!(app.mode(), InputMode::Look(_)));
        frame(&mut app, &[ESC]);
        assert_eq!(app.mode(), &InputMode::Normal);
        assert!(names(&app).is_empty());
        // The rest prompt: Esc cancels it; a letter answers it.
        let rest = (KeyCode::KeyB, "b");
        frame(&mut app, &[rest]);
        assert_eq!(app.mode(), &InputMode::Rest);
        frame(&mut app, &[ESC]);
        assert_eq!(app.mode(), &InputMode::Normal);
        assert!(names(&app).is_empty());
        frame(&mut app, &[rest, (KeyCode::KeyH, "h")]);
        assert_eq!(app.mode(), &InputMode::Normal);
        assert!(matches!(
            actions(&app).last(),
            Some(Action::Rest(ascmearc_simulation::Rest::For(_)))
        ));
    }

    #[test]
    fn using_a_tool_asks_which_way_to_dig_only_with_one_ready() {
        const USE: (KeyCode, &str) = (KeyCode::KeyU, "u");
        // A lantern ready (the showcase's): `u` turns it at once, no prompt.
        let mut app = app(true);
        frame(&mut app, &[USE]);
        assert_eq!(actions(&app), [Action::UseTool]);
        assert_eq!(app.mode(), &InputMode::Normal);
        // A pipe ready (a halfling's, from the kit): `u` smokes it at once, no prompt.
        let showcase = CONTENT.clone();
        let spec = "halfling,thief".parse().expect("a character");
        let mut world = ascmearc_simulation::World::start_run(
            showcase.clone(),
            "showcase",
            Some(3),
            Some(&spec),
            None,
            true,
        )
        .expect("run");
        let pipe = showcase.object_id("pipe").expect("pipe");
        let at = (world.perception().inventory().iter())
            .position(|s| s.object == pipe)
            .expect("the kit's pipe");
        world.apply(&Action::Equip {
            slot: "tool".into(),
            item: at,
        });
        assert_eq!(world.perception().ready_pipe(), Some(at));
        let mut app = app_with(showcase, Some(Game::from_world(world, "pip-1".into())));
        frame(&mut app, &[USE]);
        assert_eq!(actions(&app), [Action::UseTool]);
        assert_eq!(app.mode(), &InputMode::Normal);
        // Nothing ready (the quarry's start): the rules say so at once, and no prompt opens.
        let quarry = CONTENT.clone();
        let world = ascmearc_simulation::World::new(quarry.clone(), "quarry", None).expect("run");
        let mut app = app_with(quarry, Some(Game::from_world(world, "bram-1".into())));
        frame(&mut app, &[USE]);
        assert_eq!(actions(&app), [Action::Dig(Dir::N)]);
        assert_eq!(app.mode(), &InputMode::Normal);
        // In the quarry with the pick-axe ready, in the open: no wall beside, so the rules say so
        // at once.
        let quarry = |walk: &str| {
            let content = CONTENT.clone();
            let mut world =
                ascmearc_simulation::World::new(content.clone(), "quarry", None).expect("run");
            // The pick-axe after the trades' tools (`d`).
            let walk = format!("move:E pickup equip:tool:d {walk}");
            for action in ascmearc_simulation::action::parse_actions(&walk).expect("actions") {
                world.apply(&action);
            }
            app_with(content, Some(Game::from_world(world, "tamsin-1".into())))
        };
        let mut app = quarry("");
        frame(&mut app, &[USE]);
        assert_eq!(actions(&app), [Action::Dig(Dir::N)]);
        assert_eq!(app.mode(), &InputMode::Normal);
        // In the gap of the pit's wall, rock north-east and south-east: `u` asks for a
        // direction, Esc cancels it, and a direction digs.
        let mut app = quarry("move:E*4");
        frame(&mut app, &[USE]);
        assert_eq!(app.mode(), &InputMode::Way(Ask::Beside(Beside::Dig)));
        frame(&mut app, &[ESC]);
        assert_eq!(app.mode(), &InputMode::Normal);
        assert!(names(&app).is_empty() && actions(&app).is_empty());
        frame(&mut app, &[USE, EAST]);
        assert_eq!(actions(&app), [Action::Dig(Dir::E)]);
    }

    #[test]
    fn aiming_fires_at_the_cursor_cycles_targets_and_remembers_the_last() {
        use crate::ui::{Aim, AimKind, LastTarget};
        // In the arena, with the bow and arrows lying beside the player readied.
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "arena", None).expect("run");
        let ready = "move:E pickup equip:missile_weapon:b equip:missiles:c wait";
        for action in ascmearc_simulation::action::parse_actions(ready).expect("actions") {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        let aim = |app: &App| match *app.mode() {
            InputMode::Aim(aim) => Some(aim),
            _ => None,
        };
        let (fire, tab) = ((KeyCode::KeyT, "t"), (KeyCode::Tab, ""));
        // `t` aims at the nearest hostile creature in view.
        frame(&mut app, &[fire]);
        let first = aim(&app).expect("aiming");
        assert_eq!(first.kind, AimKind::Fire);
        let world = app.game().world.clone();
        let view = world.perception();
        let nearest = Aim::start(AimKind::Fire, &view, &LastTarget::default());
        assert_eq!(first, nearest);
        // Tab moves on to another creature; a direction key moves the cursor a cell.
        frame(&mut app, &[tab]);
        let second = aim(&app).expect("still aiming");
        assert_ne!(second.at, first.at);
        assert!(view.actor_at(second.at).is_some());
        frame(&mut app, &[EAST]);
        let moved = aim(&app).expect("still aiming");
        assert_eq!(moved.at, second.at.step(Dir::E));
        // `?` does nothing while aiming; Esc cancels and shoots nothing.
        frame(&mut app, &[HELP, ESC]);
        assert!(names(&app).is_empty());
        assert_eq!(aim(&app), None);
        let before = actions(&app).len();
        // Aim again, Tab to the second creature, and Enter shoots it.
        frame(&mut app, &[fire, tab, ENTER]);
        assert_eq!(aim(&app), None);
        assert_eq!(actions(&app)[before..], [Action::Fire(second.at)]);
        // The next `t` starts on that creature again if it is within range (else on the
        // nearest one that is): `t`, Enter shoots it once more.
        frame(&mut app, &[fire]);
        let reach = ascmearc_simulation::fov::radius2(first.range(&view).expect("a range"));
        let again = if second.at.dist2(view.viewer()) <= reach {
            second.at
        } else {
            first.at
        };
        assert_eq!(aim(&app).map(|a| a.at), Some(again));
        frame(&mut app, &[ENTER]);
        assert_eq!(actions(&app).last(), Some(&Action::Fire(again)));
        // `T` opens the choice of what to throw.
        frame(&mut app, &[(KeyCode::KeyT, "T")]);
        assert_eq!(names(&app), [ScreenName::Throw]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
    }

    #[test]
    fn aim_again_goes_back_to_the_same_cell() {
        // The trap hall's fireball scrolls, identified, as `a`; one aimed at the cell above.
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "traps", None).expect("run");
        let ready = "drop:a move:E pickup read:e:b";
        for action in ascmearc_simulation::action::parse_actions(ready).expect("actions") {
            world.apply(&action);
        }
        let above = world.player_pos().step(Dir::N);
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        frame(
            &mut app,
            &[(KeyCode::KeyR, "r"), (KeyCode::KeyA, "a"), NORTH],
        );
        let aimed = *app.mode();
        assert!(
            matches!(aimed, InputMode::Aim(aim) if aim.at == above),
            "{aimed:?}"
        );
        frame(&mut app, &[ENTER]);
        assert_eq!(names(&app), [ScreenName::Dialog]);
        frame(&mut app, &[NO]);
        assert_eq!(*app.mode(), aimed);
    }

    /// Only Tab turns round with Shift: a key bound to the way back goes back however it is
    /// typed.
    #[test]
    fn the_previous_target_on_a_shifted_key_goes_back() {
        use crate::input::{KeyBinding, KeyCommand};
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "arena", None).expect("run");
        let ready = "move:E pickup equip:missile_weapon:b equip:missiles:c wait";
        for action in ascmearc_simulation::action::parse_actions(ready).expect("actions") {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        let brace = KeyBinding::Char("{".into());
        (app.client.bindings_mut().0).push((brace, KeyCommand::PrevTarget));
        frame(&mut app, &[(KeyCode::KeyT, "t")]);
        let InputMode::Aim(first) = *app.mode() else {
            panic!("aiming");
        };
        let back = first.cycle(&app.game().world.perception(), false);
        assert_ne!(back, first.cycle(&app.game().world.perception(), true));
        app.client.held_mut().press(KeyCode::ShiftLeft);
        frame(&mut app, &[(KeyCode::BracketLeft, "{")]);
        assert_eq!(*app.mode(), InputMode::Aim(back));
    }

    #[test]
    fn main_menu_starts_a_run_from_presses_in_one_frame() {
        let mut app = app(false);
        app.update();
        assert_eq!(names(&app), [ScreenName::Main]);
        // Enter opens New run, and the next Enters, in the same frame, pick the Ascmearc, its
        // character's race, read the stars, the class, the talents (Random, preselected), and a
        // name (an empty field: the first random one), and start it from the summary.
        frame(&mut app, &[ENTER, ENTER, ENTER, ENTER, ENTER, ENTER, ENTER]);
        assert_eq!(
            names(&app),
            [
                ScreenName::Main,
                ScreenName::NewRun,
                ScreenName::Race,
                ScreenName::Sign,
                ScreenName::Class,
                ScreenName::ChargenTalents,
                ScreenName::Name,
                ScreenName::Summary
            ]
        );
        let name = (app.client.screens().draft()).name(&CONTENT);
        frame(&mut app, &[ENTER, WAIT]);
        assert!(app.client.run().is_some());
        assert!(names(&app).is_empty());
        assert!(
            actions(&app).is_empty(),
            "presses after the choice are dropped"
        );
        let game = app.game();
        let character = game.world.character().expect("a character");
        assert_eq!(character.spec.to_string(), "human,thief");
        assert_eq!(character.name, name);
        assert_eq!(game.save_id, format!("{}-1", name.to_lowercase()));
        frame(&mut app, &[WAIT]);
        assert_eq!(actions(&app), [Action::Wait]);
    }

    /// A release build's New run lists one scenario, the campaign's start, so it is skipped:
    /// the race step opens over it at once (reading its pick), and Esc there goes back to the
    /// main menu. (Tests are developer builds, so the stack is built by hand.)
    #[test]
    fn a_release_new_run_is_skipped_both_ways() {
        let content = CONTENT.clone();
        let release = NewRunScreen::new(&content, Some(5));
        assert!(release.skips());
        let mut stack = ScreenStack::default();
        stack
            .screens
            .push(Screen::Menu(MainMenu::main(None, false)));
        stack.screens.push(Screen::NewRun(release));
        let draft = stack.draft();
        let pick = draft.scenario.as_ref().map(|p| p.id.as_str());
        assert_eq!(pick, Some("ascmearc"));
        let race = ChoiceScreen::new(Step::Race, &content, &draft);
        stack.screens.push(Screen::Choice(race));
        stack.close();
        assert_eq!(stack.names(), [ScreenName::Main]);
        // A developer build's New run is shown, and closing what is above it leaves it open.
        stack
            .screens
            .push(Screen::NewRun(NewRunScreen::new(&content, None)));
        stack
            .screens
            .push(Screen::Settings(SettingsScreen::default()));
        stack.close();
        assert_eq!(stack.names(), [ScreenName::Main, ScreenName::NewRun]);
    }

    /// The main menu, then New run, then creation's race step.
    fn at_the_race() -> App {
        let mut app = app(false);
        app.update();
        frame(&mut app, &[ENTER, ENTER]);
        assert_eq!(names(&app).last(), Some(&ScreenName::Race));
        app
    }

    /// Moves down the race or class step's list to the option `id`; `None` is Random.
    fn select(app: &mut App, id: Option<&str>) {
        let race = names(app).last() == Some(&ScreenName::Race);
        for _ in 0..60 {
            let chosen = app.client.screens().draft().chosen;
            if (if race { chosen.race } else { chosen.class }).as_deref() == id {
                return;
            }
            frame(app, &[DOWN]);
        }
        panic!("{id:?} is not listed");
    }

    /// Goes from the race or class step to the summary, a `race` warrior with chance's talents
    /// and name. Each step entered on the way, as it first shows.
    fn go_forward(app: &mut App, race: &str) -> Vec<String> {
        let mut seen = Vec::new();
        while names(app).last() != Some(&ScreenName::Summary) {
            match names(app).last() {
                Some(ScreenName::Race) => select(app, Some(race)),
                Some(ScreenName::Class) => select(app, Some("warrior")),
                _ => {}
            }
            frame(app, &[ENTER]);
            let mut console = Console::default();
            console.resize(100, 50);
            app.client.screens().draw(
                &mut console,
                &Settings::default(),
                &Bindings::default(),
                &ParticleLimits::default(),
            );
            seen.push(crate::ui::screen_snapshots::text(&console));
        }
        seen
    }

    /// Whichever way a step is gone back to, it keeps its own choice, and every step after it
    /// shows as in a new creation when it is reached again.
    #[test]
    fn going_back_in_creation_forgets_the_steps_left() {
        const TAB: (KeyCode, &str) = (KeyCode::Tab, "");
        const K: (KeyCode, &str) = (KeyCode::KeyK, "K");
        let by_hand = (Some("dwarf"), Some("ranger"), 3);
        let one_talent = (Some("dwarf"), Some("ranger"), 1);
        let by_chance = (None, None, 0);
        // The first character (race, class, talents marked by hand; none: Random's), and the
        // way back from the step that leaves them on.
        let rows: [(_, &[_], _); 6] = [
            (by_hand, &[ESC; 5], ScreenName::Race),
            (by_hand, &[ESC; 3], ScreenName::Class),
            // The summary's Race row.
            (by_hand, &[DOWN, DOWN, ENTER], ScreenName::Race),
            (by_chance, &[ESC; 5], ScreenName::Race),
            (one_talent, &[ESC], ScreenName::Class),
            // To the main menu, and creation anew.
            (
                by_hand,
                &[ESC, ESC, ESC, ESC, ESC, ESC, ESC, ENTER, ENTER],
                ScreenName::Race,
            ),
        ];
        for (i, ((race, class, marks), back, to)) in rows.into_iter().enumerate() {
            let mut app = at_the_race();
            select(&mut app, race);
            frame(&mut app, &[ENTER, ENTER]);
            select(&mut app, class);
            frame(&mut app, &[ENTER]);
            let marked = |app: &App| app.client.screens().draft().chosen.talents.len();
            for _ in 0..20 {
                if marked(&app) < marks {
                    frame(&mut app, &[DOWN, ENTER]);
                }
            }
            if marks == 0 {
                frame(&mut app, &[ENTER]);
            }
            if names(&app).last() == Some(&ScreenName::Name) {
                frame(&mut app, &[if marks == 0 { TAB } else { K }, ENTER]);
            }
            let made = app.client.screens().draft().chosen;
            assert!(made.talents.len() >= marks.max(1), "row {i}: {made:?}");
            for key in back {
                frame(&mut app, &[*key]);
            }
            assert_eq!(names(&app).last(), Some(&to), "row {i}");
            if back.len() <= 5 {
                let class = made.class.filter(|_| to == ScreenName::Class);
                let kept = Picks {
                    race: made.race,
                    class,
                    ..Picks::default()
                };
                assert_eq!(app.client.screens().draft().chosen, kept, "row {i}");
            }
            // On with another race, or from the class step with another class.
            let race = if to == ScreenName::Race { "halfling" } else { "dwarf" };
            let again = go_forward(&mut app, race);
            let new = go_forward(&mut at_the_race(), race);
            assert_eq!(again, new[new.len() - again.len()..], "row {i}");
        }
    }

    /// In Grimbold's store in the courtyard with 60 gold (a), a scroll of light
    /// (b), and an unpaid dagger (c), on the cell inside the open door (to the west): each
    /// picked up where it lies (put there, no walk).
    fn in_the_shop(content: Arc<Content>) -> ascmearc_simulation::World {
        let mut world = ascmearc_simulation::World::new(content, "courtyard", None).expect("run");
        let walk = "drop:a goto:42,10 pickup goto:44,8 pickup:b goto:56,13 pickup goto:54,14 \
                    open:W";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        assert_eq!(world.player_pos(), ascmearc_simulation::Pos::new(54, 14));
        world
    }

    #[test]
    fn leaving_a_shop_owing_asks_to_pay_and_leave_or_be_turned_back() {
        let content = CONTENT.clone();
        let world = in_the_shop(content.clone());
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        let (west, yes, no) = (WEST, (KeyCode::KeyY, "y"), (KeyCode::KeyN, "n"));
        frame(&mut app, &[west]);
        assert_eq!(names(&app), [ScreenName::Dialog], "pay and leave?");
        assert!(
            actions(&app).is_empty(),
            "nothing happens before the answer"
        );
        // Esc, `n`, and Enter on the first selection (Don't pay) all send the step, which the
        // rules turn back.
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app), [Action::Move(Dir::W)]);
        for answer in [no, ENTER] {
            let before = actions(&app).len();
            frame(&mut app, &[west, answer]);
            assert!(names(&app).is_empty());
            assert_eq!(actions(&app)[before..], [Action::Move(Dir::W)]);
        }
        // Yes pays and leaves in one action.
        frame(&mut app, &[west, yes]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).last(), Some(&Action::Pay(Some(Dir::W))));
        // `p` pays without asking or leaving.
        let paid = actions(&app).len();
        frame(&mut app, &[(KeyCode::KeyP, "p")]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).len(), paid + 1);
        assert_eq!(actions(&app).last(), Some(&Action::Pay(None)));
        // A held key stops at the shop's edge: repeats never open the dialog.
        let mut held = key(west.0, west.1);
        held.repeat = true;
        app.client.key(held);
        app.update();
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).len(), paid + 1);
    }

    /// Blink read off a scroll chosen on its list, and the stairs' key: the one question, whose
    /// answer "stay" sends nothing, and "leave without paying" the action, not asked again.
    #[test]
    fn a_debtors_own_way_out_asks_before_it_is_sent() {
        let content = CONTENT.clone();
        let mut shop = in_the_shop(content.clone());
        let mut town =
            ascmearc_simulation::World::new(content.clone(), "ceaptun", None).expect("run");
        let walk = |world: &mut ascmearc_simulation::World, walk: &str| {
            for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
                world.apply(&action);
            }
        };
        walk(&mut shop, "wish:scroll_of_blink identify");
        walk(&mut town, "goto:29,5 pickup");
        let blink = shop.perception().inventory().len() - 1;
        let (r, up) = ((KeyCode::KeyR, "r"), (KeyCode::Comma, "<"));
        let read = Action::Read {
            item: blink,
            target: None,
        };
        let down = (KeyCode::ArrowDown, "");
        for (world, keys, wanted) in [
            (shop, vec![r, down, ENTER], read),
            (town, vec![up], Action::Ascend),
        ] {
            let mut app = app_with(
                content.clone(),
                Some(Game::from_world(world, "tamsin-1".into())),
            );
            frame(&mut app, &keys);
            assert_eq!(names(&app), [ScreenName::Dialog], "{wanted:?}");
            frame(&mut app, &[ESC]);
            assert!(names(&app).is_empty(), "{wanted:?}");
            assert!(actions(&app).is_empty(), "{wanted:?}: nothing was sent");
            frame(&mut app, &keys);
            frame(&mut app, &[(KeyCode::ArrowUp, ""), ENTER]);
            assert!(names(&app).is_empty(), "{wanted:?}");
            assert_eq!(actions(&app), [wanted]);
        }
    }

    /// Walking into what offers an action asks; the question costs nothing, a held key
    /// neither opens nor answers it, and yes uses the ability as the menu does.
    #[test]
    fn walking_into_what_offers_an_action_asks_and_a_press_answers() {
        let yes = (KeyCode::KeyY, "y");
        let held = |app: &mut App, (code, text): (KeyCode, &str)| {
            let mut press = key(code, text);
            press.repeat = true;
            app.client.key(press);
            app.update();
        };
        for (scenario, walk, used) in [("spring", "move:N*5", Action::Drink)] {
            let content = CONTENT.clone();
            let mut world =
                ascmearc_simulation::World::new(content.clone(), scenario, None).expect("run");
            for action in ascmearc_simulation::action::parse_actions(walk).expect("walk") {
                world.apply(&action);
            }
            let game = Game::from_world(world, "tamsin-1".into());
            let mut app = app_with(content, Some(game));

            // A held key arriving here stops, without a question or a step.
            held(&mut app, NORTH);
            assert!(names(&app).is_empty(), "{scenario}");
            // A press opens it; repeats of that key, or of an answer, leave it unanswered.
            frame(&mut app, &[NORTH]);
            assert_eq!(names(&app), [ScreenName::Dialog], "{scenario}");
            held(&mut app, NORTH);
            held(&mut app, yes);
            assert_eq!(names(&app), [ScreenName::Dialog], "{scenario}");
            // Esc leaves it, and it stays gone while the key is held.
            frame(&mut app, &[ESC]);
            held(&mut app, NORTH);
            assert!(names(&app).is_empty(), "{scenario}");
            // So does Enter, on the safe answer selected first.
            frame(&mut app, &[NORTH]);
            frame(&mut app, &[ENTER]);
            assert!(names(&app).is_empty(), "{scenario}");
            assert!(actions(&app).is_empty(), "{scenario}: no action, no time");

            frame(&mut app, &[NORTH]);
            frame(&mut app, &[yes]);
            // The ability's action.
            assert!(names(&app).is_empty(), "{scenario}");
            assert_eq!(actions(&app), std::slice::from_ref(&used), "{scenario}");
        }
    }

    /// Walking into an anvil opens Metalcraft's screen at once for one trained in it (the
    /// forge's craftsperson), asking nothing and taking no time; a held key does not. Untrained
    /// (a thief), it opens Temper alone, as freely.
    #[test]
    fn walking_into_an_anvil_opens_metalcraft_for_the_trained_and_temper_for_the_rest() {
        let content = CONTENT.clone();
        let metal = content.skill_id("metalcraft").expect("metalcraft");
        let walked = |spec: Option<&str>| {
            let spec: Option<ascmearc_simulation::character::CharacterSpec> =
                spec.map(|s| s.parse().expect("a character"));
            let mut world = ascmearc_simulation::World::with_character(
                content.clone(),
                "forge",
                None,
                spec.as_ref(),
            )
            .expect("run");
            world.apply(&Action::Move(Dir::E));
            app_with(
                content.clone(),
                Some(Game::from_world(world, "tamsin-1".into())),
            )
        };
        let mut app = walked(None);
        let mut held = key(NORTH.0, NORTH.1);
        held.repeat = true;
        app.client.key(held);
        app.update();
        assert!(names(&app).is_empty());
        frame(&mut app, &[NORTH]);
        assert_eq!(names(&app), [ScreenName::Profession(metal)]);
        assert!(actions(&app).is_empty(), "no action, no time");
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        let mut app = walked(Some("human,thief"));
        frame(&mut app, &[NORTH]);
        assert_eq!(names(&app), [ScreenName::Temper]);
        assert!(actions(&app).is_empty(), "no action, no time");
    }

    #[test]
    fn dropping_what_a_shop_buys_asks_whether_to_sell() {
        use ascmearc_simulation::Positions;
        let content = CONTENT.clone();
        let world = in_the_shop(content.clone());
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        let (d, b, yes, no) = (
            (KeyCode::KeyD, "d"),
            (KeyCode::KeyB, "b"),
            (KeyCode::KeyY, "y"),
            (KeyCode::KeyN, "n"),
        );
        frame(&mut app, &[d, b, ENTER]);
        assert_eq!(names(&app), [ScreenName::Dialog], "sell?");
        assert!(actions(&app).is_empty());
        // No keeps it (nothing is dropped); yes sells.
        frame(&mut app, &[no]);
        assert_eq!((names(&app), actions(&app)), (vec![], vec![]));
        frame(&mut app, &[d, b, ENTER, yes]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app), [Action::Sell(Positions::of([1]))]);
        // Putting back the unpaid dagger (`a`, its class first) is a plain drop: nothing to sell.
        frame(&mut app, &[d, (KeyCode::KeyA, "a"), ENTER]);
        assert!(names(&app).is_empty());
        assert_eq!(
            actions(&app).last(),
            Some(&Action::Drop(Positions::of([2])))
        );
    }

    #[test]
    fn pick_up_drop_and_inventory_open_screens_that_choose_actions() {
        use ascmearc_simulation::Positions;
        let content = CONTENT.clone();
        let game = Game::from_world(on_the_pile(content.clone()), "tamsin-1".into());
        let mut app = app_with(content, Some(game));
        // Two stacks are left on the pile: `,` opens the choice; a letter and Enter pick up,
        // and the next press in the same frame is gameplay again.
        let (comma, b, i, d) = (
            (KeyCode::Comma, ","),
            (KeyCode::KeyB, "b"),
            (KeyCode::KeyI, "I"),
            (KeyCode::KeyD, "d"),
        );
        frame(&mut app, &[comma]);
        assert_eq!(names(&app), [ScreenName::PickUp]);
        frame(&mut app, &[b, ENTER, WAIT]);
        assert!(names(&app).is_empty());
        assert_eq!(
            actions(&app),
            [Action::PickUp(Positions::of([1])), Action::Wait]
        );
        // `;` picks up too; Esc cancels without an action.
        frame(&mut app, &[(KeyCode::Semicolon, ";"), ESC]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).len(), 2);
        // The inventory opens and closes on `I`; `d` chooses what to drop.
        frame(&mut app, &[i]);
        assert_eq!(names(&app), [ScreenName::Inventory]);
        frame(&mut app, &[i]);
        assert!(names(&app).is_empty());
        frame(&mut app, &[d, ENTER]);
        assert_eq!(
            actions(&app).last(),
            Some(&Action::Drop(Positions::of([0])))
        );
        assert!(names(&app).is_empty());
        // `d` opens the inventory in its drop mode: Esc closes it, nothing dropped. `D` in the
        // inventory turns the mode on; Esc there goes back to the plain inventory.
        let count = actions(&app).len();
        frame(&mut app, &[d]);
        assert_eq!(names(&app), [ScreenName::Drop]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        frame(&mut app, &[i, (KeyCode::KeyD, "D")]);
        assert_eq!(names(&app), [ScreenName::Drop]);
        frame(&mut app, &[ESC]);
        assert_eq!(names(&app), [ScreenName::Inventory]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).len(), count);
    }

    #[test]
    fn the_equipment_screen_chooses_what_goes_in_a_slot_and_stays_open() {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
        // The storeroom's chain mail shirt and iron helm, picked up where they lie.
        let walk = "drop:a goto:18,13 pickup";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        assert_eq!(world.perception().inventory().len(), 2);
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        let (i, c, a) = (
            (KeyCode::KeyI, "i"),
            (KeyCode::KeyC, "c"),
            (KeyCode::KeyA, "a"),
        );
        frame(&mut app, &[i]);
        assert_eq!(names(&app), [ScreenName::Equipment]);
        // `c` is the body's letter: its choice opens over the equipment screen.
        frame(&mut app, &[c]);
        assert_eq!(names(&app), [ScreenName::Equipment, ScreenName::EquipItem]);
        // Esc goes back to the equipment screen; `c` again, then `a` puts the mail on and
        // returns there, and the press after it in the same frame goes to it.
        frame(&mut app, &[ESC]);
        assert_eq!(names(&app), [ScreenName::Equipment]);
        frame(&mut app, &[c, a, (KeyCode::KeyA, "a")]);
        let wear = Action::Equip {
            slot: "body".into(),
            item: 0,
        };
        assert_eq!(actions(&app), [wear]);
        assert_eq!(names(&app), [ScreenName::Equipment, ScreenName::EquipItem]);
        frame(&mut app, &[ESC, ESC]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).len(), 1);
    }

    #[test]
    fn the_equipment_screen_shows_what_was_done_once_it_is_done() {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
        let walk = "drop:a goto:18,13 pickup";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        // The simulation applies what was chosen; the screens are refreshed after it.
        app.then.extend([apply_each, Client::refresh_screens]);
        let worn = |app: &App| {
            let stack = app.client.screens();
            let mut console = Console::default();
            console.resize(80, 30);
            stack.screens[0..1].iter().for_each(|s| {
                if let Screen::Equipment(screen) = s {
                    screen.draw(&mut console);
                }
            });
            (0..30)
                .map(|y| {
                    (0..80)
                        .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                        .collect()
                })
                .find(|l: &String| l.contains("c  Body"))
                .unwrap_or_default()
        };
        frame(&mut app, &[(KeyCode::KeyI, "i")]);
        assert!(worn(&app).contains('—'), "{}", worn(&app));
        frame(&mut app, &[(KeyCode::KeyC, "c"), (KeyCode::KeyA, "a")]);
        assert_eq!(names(&app), [ScreenName::Equipment]);
        assert!(worn(&app).contains("a chain mail shirt"), "{}", worn(&app));
        let game = app.game();
        assert!(
            game.world
                .messages()
                .iter()
                .any(|m| m.text == "You put on a chain mail shirt.")
        );
    }

    #[test]
    fn the_character_screen_opens_and_closes_on_at_and_takes_no_time() {
        let mut app = app(true);
        let at = (KeyCode::Digit2, "@");
        frame(&mut app, &[at]);
        assert_eq!(names(&app), [ScreenName::Character]);
        // Presses go to the screen: no gameplay while it is open.
        frame(&mut app, &[WAIT, (KeyCode::KeyK, "k")]);
        assert_eq!(names(&app), [ScreenName::Character]);
        frame(&mut app, &[at]);
        assert!(names(&app).is_empty());
        frame(&mut app, &[at, ESC]);
        assert!(names(&app).is_empty(), "Esc closes it rather than pausing");
        assert!(actions(&app).is_empty());
    }

    #[test]
    fn info_screen_digits_replace_the_page_and_esc_returns_to_play() {
        let mut app = app(true);
        let digit = |n: u8| {
            let code = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3][usize::from(n) - 1];
            (code, ["1", "2", "3"][usize::from(n) - 1])
        };
        // Digits do nothing in play.
        frame(&mut app, &[digit(2)]);
        assert!(names(&app).is_empty());
        assert!(actions(&app).is_empty());
        frame(&mut app, &[(KeyCode::Digit2, "@")]);
        assert_eq!(names(&app), [ScreenName::Character]);
        frame(&mut app, &[digit(2)]);
        assert_eq!(names(&app), [ScreenName::Inventory], "replaced, not pushed");
        frame(&mut app, &[digit(3)]);
        assert_eq!(names(&app), [ScreenName::Equipment]);
        // Its own page, a page that does not exist, and the numpad change nothing.
        frame(
            &mut app,
            &[digit(3), (KeyCode::Digit0, "0"), (KeyCode::Numpad1, "1")],
        );
        assert_eq!(names(&app), [ScreenName::Equipment]);
        // A sub-step is not a page: its digits are its own.
        frame(&mut app, &[(KeyCode::KeyC, "c")]);
        assert_eq!(names(&app), [ScreenName::Equipment, ScreenName::EquipItem]);
        frame(&mut app, &[digit(1)]);
        assert_eq!(names(&app), [ScreenName::Equipment, ScreenName::EquipItem]);
        frame(&mut app, &[ESC, digit(1), digit(2), ESC]);
        assert!(
            names(&app).is_empty(),
            "Esc returns to where the first was opened"
        );
        assert!(actions(&app).is_empty());
    }

    /// A numpad press with Num Lock off: the physical key, the arrow (or Home, ...) it stands
    /// for, and no text (winit 0.30 on Windows and X11/Wayland).
    fn num_lock_off(code: KeyCode, logical: Key) -> KeyInput {
        KeyInput {
            logical_key: logical,
            ..key(code, "")
        }
    }

    #[test]
    fn the_numpad_navigates_screens_as_the_arrows_do() {
        const NUM_ENTER: (KeyCode, &str) = (KeyCode::NumpadEnter, "");
        const SOUTH: (KeyCode, &str) = (KeyCode::Numpad2, "2");
        // A menu and the dialog: in the pause menu 8 wraps up to Quit and NumEnter asks; in the
        // dialog 8 moves from No to Yes, and NumEnter takes it.
        let mut menu = app(true);
        frame(&mut menu, &[ESC, NORTH, NUM_ENTER]);
        assert_eq!(names(&menu), [ScreenName::Pause, ScreenName::Dialog]);
        frame(&mut menu, &[NORTH, NUM_ENTER]);
        assert_eq!(saves_sent(&menu), [SaveCommand::SaveAndQuit]);
        // Info pages: the numpad's digits never turn a page, Num Lock on or off.
        let mut pages = app(true);
        frame(&mut pages, &[(KeyCode::KeyI, "I")]);
        assert_eq!(names(&pages), [ScreenName::Inventory]);
        frame(&mut pages, &[SOUTH, (KeyCode::Numpad3, "3"), NORTH]);
        pages
            .client
            .key(num_lock_off(KeyCode::Numpad3, Key::PageDown));
        pages.update();
        assert_eq!(names(&pages), [ScreenName::Inventory]);
        assert!(actions(&pages).is_empty());
        // The look cursor takes the numpad's diagonals, Num Lock on or off.
        let mut look = app(true);
        frame(&mut look, &[(KeyCode::KeyL, "l")]);
        let InputMode::Look(at) = mode(&look) else {
            panic!("looking")
        };
        frame(&mut look, &[(KeyCode::Numpad3, "3")]);
        look.client
            .key(num_lock_off(KeyCode::Numpad3, Key::PageDown));
        look.update();
        assert_eq!(mode(&look), InputMode::Look(at.step(Dir::SE).step(Dir::SE)));
        // A paged list: 2 moves down to the pile's second stack, NumEnter picks it up.
        let shared = CONTENT.clone();
        let game = Game::from_world(on_the_pile(shared.clone()), "tamsin-1".into());
        let mut list = app_with(shared, Some(game));
        frame(&mut list, &[(KeyCode::Comma, ",")]);
        list.client
            .key(num_lock_off(KeyCode::Numpad2, Key::ArrowDown));
        list.update();
        frame(&mut list, &[NUM_ENTER]);
        assert_eq!(
            actions(&list),
            [Action::PickUp(ascmearc_simulation::Positions::of([1]))]
        );
        // A text field: the numpad's digits type, and NumEnter accepts. (Six Enters reach the
        // Name step of New run.)
        let mut field = app(false);
        field.update();
        frame(&mut field, &[ENTER; 6]);
        assert_eq!(names(&field).last(), Some(&ScreenName::Name));
        frame(&mut field, &[(KeyCode::KeyE, "E"), NORTH, SOUTH, NUM_ENTER]);
        assert_eq!(names(&field).last(), Some(&ScreenName::Summary));
        let name = (field.client.screens().draft()).name(&CONTENT);
        assert_eq!(name, "E82");
    }

    const SKILLS: (KeyCode, &str) = (KeyCode::KeyW, "W");

    /// `W` opens the Skills screen at its Weapons section: one screen, one name.
    #[test]
    fn w_opens_the_skills_screen() {
        let mut app = app(true);
        frame(&mut app, &[SKILLS]);
        assert_eq!(names(&app), [ScreenName::Skills]);
    }

    #[test]
    fn a_play_key_on_the_skills_screen_keeps_it_open() {
        let mut app = app(true);
        frame(&mut app, &[SKILLS]);
        frame(&mut app, &[WAIT]);
        assert_eq!(names(&app), [ScreenName::Skills]);
    }

    #[test]
    fn w_closes_the_skills_screen_and_no_time_passes() {
        let mut app = app(true);
        frame(&mut app, &[SKILLS]);
        frame(&mut app, &[WAIT]);
        frame(&mut app, &[SKILLS]);
        assert!(names(&app).is_empty());
        assert!(actions(&app).is_empty(), "no time passes");
    }

    #[test]
    fn a_disarm_key_with_no_known_trap_beside_is_refused_at_once() {
        // Disarming is an ability: unbound by default. Bound (here to `Y`), with no trap known
        // beside the showcase's thief, the rules say so at once, with no prompt.
        let mut app = app(true);
        {
            let bindings = app.client.bindings_mut();
            let disarm = crate::input::KeyCommand::Disarm;
            assert!(bindings.keys_of(disarm).is_empty());
            let key = crate::input::KeyBinding::from_text("Y").expect("a key");
            bindings.0.push((key, disarm));
        }
        frame(&mut app, &[(KeyCode::KeyY, "Y")]);
        assert_eq!(actions(&app), [Action::Disarm(Dir::N)]);
        assert_eq!(app.mode(), &InputMode::Normal);
    }

    /// A run of the showcase's thief after `walk`.
    fn thief_after(walk: &str) -> App {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        app_with(content, Some(Game::from_world(world, "tamsin-1".into())))
    }

    /// The ways to the creatures the player sees beside them, in compass order.
    fn ways_to_creatures(app: &App) -> Vec<Dir> {
        let game = app.game();
        let view = game.world.perception();
        let ways = view.ways(ascmearc_simulation::beside::Beside::Chat);
        ways.expect("chat is aimed beside")
    }

    #[test]
    fn picking_a_lock_acts_at_once_on_the_one_door_beside() {
        let mode = |app: &App| *app.mode();
        // Below the hall's door, the showcase's thief (trained in Open lock): `a` `f` (Pick
        // lock, after their birth sign's stare, Bede, Throw your voice, Disarm, and Listen) picks
        // it at once, with no prompt.
        let mut app = thief_after("move:N*3");
        frame(&mut app, &[(KeyCode::KeyA, "a"), (KeyCode::KeyF, "f")]);
        assert!(names(&app).is_empty());
        assert_eq!(mode(&app), InputMode::Normal);
        assert_eq!(actions(&app), [Action::PickLock(Dir::N)]);
        // Its own key is unbound by default; bound (here to `B`), it does the same.
        let mut app = thief_after("move:N*3");
        {
            let bindings = app.client.bindings_mut();
            let pick = crate::input::KeyCommand::PickLock;
            assert!(bindings.keys_of(pick).is_empty());
            let key = crate::input::KeyBinding::from_text("B").expect("a key");
            bindings.0.push((key, pick));
        }
        frame(&mut app, &[(KeyCode::KeyB, "B")]);
        assert_eq!(actions(&app), [Action::PickLock(Dir::N)]);
        assert_eq!(mode(&app), InputMode::Normal);
    }

    #[test]
    fn opening_and_closing_act_at_once_on_the_one_door_beside_and_kick_always_asks() {
        const OPEN: (KeyCode, &str) = (KeyCode::KeyO, "o");
        const CLOSE: (KeyCode, &str) = (KeyCode::KeyC, "c");
        let mode = |app: &App| *app.mode();
        // Nothing beside: the rules refuse at once, toward the first way (no wall beside).
        let mut app = app(true);
        frame(&mut app, &[OPEN]);
        assert_eq!(actions(&app), [Action::Open(Dir::N)]);
        assert_eq!(mode(&app), InputMode::Normal);
        // One door beside: opened at once; then closed at once.
        let mut app = thief_after("move:N*3");
        frame(&mut app, &[OPEN]);
        assert_eq!(actions(&app), [Action::Open(Dir::N)]);
        assert_eq!(mode(&app), InputMode::Normal);
        let mut app = thief_after("move:N*3 open:N");
        frame(&mut app, &[CLOSE]);
        assert_eq!(actions(&app), [Action::Close(Dir::N)]);
        // Kick asks whatever is beside.
        frame(&mut app, &[KICK]);
        assert!(matches!(mode(&app), InputMode::Way(_)));
        frame(&mut app, &[EAST]);
        assert_eq!(actions(&app).last(), Some(&Action::Kick(Dir::E)));
    }

    #[test]
    fn a_professions_row_opens_its_recipes_and_esc_closes_them() {
        // The forge's craftsperson's `a` `c` is Metalcraft… (after the birth sign's stare and
        // Bede): its screen, over the menu's place.
        let content = CONTENT.clone();
        let metal = content.skill_id("metalcraft").expect("metalcraft");
        let world = ascmearc_simulation::World::new(content.clone(), "forge", None).expect("run");
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        frame(&mut app, &[(KeyCode::KeyA, "a"), (KeyCode::KeyC, "c")]);
        assert_eq!(names(&app), [ScreenName::Profession(metal)]);
        assert!(actions(&app).is_empty());
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
    }

    /// A craft confirmed closes every crafting screen, the wizard's and the profession's
    /// recipes beneath it, back to the map, with or without the optional pommel; declined, the
    /// dialog closes back to the wizard's last step.
    #[test]
    fn a_craft_confirmed_closes_the_wizard_and_the_recipes() {
        const C: (KeyCode, &str) = (KeyCode::KeyC, "c");
        const MINUS: (KeyCode, &str) = (KeyCode::Minus, "-");
        let (yes, no) = ((KeyCode::KeyY, "y"), (KeyCode::KeyN, "n"));
        let content = CONTENT.clone();
        let metal = content.skill_id("metalcraft").expect("metalcraft");
        let dagger = content.recipes().id("dagger").expect("dagger");
        let forge = || {
            let mut world =
                ascmearc_simulation::World::new(content.clone(), "forge", None).expect("run");
            for action in
                ascmearc_simulation::action::parse_actions("move:E pickup").expect("parses")
            {
                world.apply(&action);
            }
            let game = Game::from_world(world, "tamsin-1".into());
            let mut app = app_with(content.clone(), Some(game));
            frame(&mut app, &[(KeyCode::KeyA, "a"), (KeyCode::KeyC, "c")]);
            assert_eq!(names(&app), [ScreenName::Profession(metal)]);
            // The dagger (`c`), its metal (`c`): the pommel step.
            frame(&mut app, &[C, C]);
            assert_eq!(
                names(&app),
                [ScreenName::Profession(metal), ScreenName::CraftPick(dagger)]
            );
            app
        };
        for pommel in [(KeyCode::KeyA, "a"), MINUS] {
            let mut app = forge();
            frame(&mut app, &[pommel]);
            assert_eq!(names(&app).last(), Some(&ScreenName::Dialog));
            frame(&mut app, &[no]);
            assert_eq!(
                names(&app),
                [ScreenName::Profession(metal), ScreenName::CraftPick(dagger)],
                "declined: back to the last step"
            );
            frame(&mut app, &[pommel, yes]);
            assert!(names(&app).is_empty(), "{:?}", names(&app));
            assert!(
                matches!(actions(&app)[..], [Action::Craft { .. }]),
                "{:?}",
                actions(&app)
            );
        }
    }

    /// `play` ends in a catch-all, so the compiler does not ask for a new command's arm.
    #[test]
    fn every_command_of_play_does_something() {
        use crate::settings::{bindings::Context, keys::REBINDABLE};
        for &command in REBINDABLE.iter().filter(|c| c.context() == Context::Play) {
            let mut app = app(true);
            let key = crate::input::KeyBinding::from_text("Y").expect("a key");
            app.client.bindings_mut().0 = vec![(key, command)];
            frame(&mut app, &[(KeyCode::KeyY, "Y")]);
            let idle = names(&app).is_empty()
                && actions(&app).is_empty()
                && *app.mode() == InputMode::Normal;
            assert!(!idle, "{command:?}");
        }
    }

    #[test]
    fn stealing_acts_at_once_on_one_beside_and_asks_among_several() {
        let mode = |app: &App| *app.mode();
        // The showcase's thief can steal; an ally beside is someone to rob: `a` `f` (Steal)
        // steals from it at once.
        let mut app = thief_after("ally:panther");
        let [one] = ways_to_creatures(&app)[..] else {
            panic!("one ally beside");
        };
        frame(&mut app, &[(KeyCode::KeyA, "a"), (KeyCode::KeyF, "f")]);
        assert!(names(&app).is_empty());
        assert_eq!(mode(&app), InputMode::Normal);
        assert_eq!(actions(&app), [Action::Steal(one)]);
        // Two beside: it asks for a direction in the message line, and a direction steals.
        let mut app = thief_after("ally:panther:2");
        assert_eq!(ways_to_creatures(&app).len(), 2);
        frame(&mut app, &[(KeyCode::KeyA, "a"), (KeyCode::KeyF, "f")]);
        assert_eq!(mode(&app), STEAL_WAY);
        frame(&mut app, &[EAST]);
        assert_eq!(actions(&app), [Action::Steal(Dir::E)]);
        // Unbound by default; bound (here to `Y`), it asks the same.
        let mut app = thief_after("ally:panther:2");
        {
            let bindings = app.client.bindings_mut();
            let steal = crate::input::KeyCommand::Steal;
            assert!(bindings.keys_of(steal).is_empty());
            let key = crate::input::KeyBinding::from_text("Y").expect("a key");
            bindings.0.push((key, steal));
        }
        frame(&mut app, &[(KeyCode::KeyY, "Y")]);
        assert_eq!(mode(&app), STEAL_WAY);
        frame(&mut app, &[WEST]);
        assert_eq!(actions(&app), [Action::Steal(Dir::W)]);
        assert_eq!(mode(&app), InputMode::Normal);
        // Nobody beside: refused at once, no prompt.
        let mut app = self::app(true);
        {
            let bindings = app.client.bindings_mut();
            let key = crate::input::KeyBinding::from_text("Y").expect("a key");
            bindings.0.push((key, crate::input::KeyCommand::Steal));
        }
        frame(&mut app, &[(KeyCode::KeyY, "Y")]);
        assert_eq!(actions(&app), [Action::Steal(Dir::N)]);
        assert_eq!(mode(&app), InputMode::Normal);
    }

    #[test]
    fn the_abilities_menu_uses_an_ability_and_remembers_it_for_the_quick_repeat() {
        const ABILITIES: (KeyCode, &str) = (KeyCode::KeyA, "a");
        const REPEAT: (KeyCode, &str) = (KeyCode::KeyX, "X");
        let mode = |app: &App| *app.mode();
        // With no trap known: the menu opens on `a`; Disarm a trap (`d`) is greyed out, so its
        // letter only says why; Esc closes the menu, and no time passed.
        let mut app = app(true);
        frame(&mut app, &[ABILITIES]);
        assert_eq!(names(&app), [ScreenName::Abilities]);
        frame(&mut app, &[(KeyCode::KeyD, "d")]);
        assert_eq!(names(&app), [ScreenName::Abilities]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty() && actions(&app).is_empty());
        // The quick repeat with nothing used yet opens the menu.
        frame(&mut app, &[REPEAT]);
        assert_eq!(names(&app), [ScreenName::Abilities]);
        // Two allies beside: `a` `f` closes the menu and asks for a direction; a direction
        // steals.
        let mut app = thief_after("ally:panther:2");
        frame(&mut app, &[ABILITIES, (KeyCode::KeyF, "f")]);
        assert!(names(&app).is_empty());
        assert_eq!(mode(&app), STEAL_WAY);
        frame(&mut app, &[EAST]);
        assert_eq!(actions(&app), [Action::Steal(Dir::E)]);
        let stack = app.client.screens();
        assert_eq!(stack.last_ability(), Some(Ability::Steal));
        // `X` uses it again; Esc cancels the direction prompt rather than pausing.
        frame(&mut app, &[REPEAT]);
        assert_eq!(mode(&app), STEAL_WAY);
        frame(&mut app, &[ESC]);
        assert_eq!(mode(&app), InputMode::Normal);
        assert!(names(&app).is_empty());
        // The menu opens on it, so Enter repeats it too.
        frame(&mut app, &[ABILITIES, ENTER, WEST]);
        assert_eq!(
            actions(&app),
            [Action::Steal(Dir::E), Action::Steal(Dir::W)]
        );
    }

    /// A run of a bard, who throws their voice (Bluff's use), with a key bound for it
    /// (`B`: unbound by default).
    fn bard() -> App {
        let content = CONTENT.clone();
        let spec: ascmearc_simulation::character::CharacterSpec =
            "human,bard".parse().expect("a bard");
        let world = ascmearc_simulation::World::start_run(
            content.clone(),
            "showcase",
            None,
            Some(&spec),
            None,
            false,
        )
        .expect("run");
        let mut app = app_with(content, Some(Game::from_world(world, "bard-1".into())));
        let bindings = app.client.bindings_mut();
        let command = crate::input::KeyCommand::ThrowVoice;
        assert!(bindings.keys_of(command).is_empty(), "unbound by default");
        let key = crate::input::KeyBinding::from_text("B").expect("a key");
        bindings.0.push((key, command));
        app
    }

    #[test]
    fn a_thrown_voice_is_aimed_at_a_cell() {
        let mode = |app: &App| *app.mode();
        // The bard's Throw your voice starts aiming, on the player (no one in view); two steps
        // east and Enter throw it there.
        let mut app = bard();
        let me = app.game().world.player_pos();
        frame(&mut app, &[(KeyCode::KeyB, "B")]);
        assert!(names(&app).is_empty());
        let aim = match mode(&app) {
            InputMode::Aim(aim) => aim,
            other => panic!("aiming, not {other:?}"),
        };
        assert_eq!(aim.kind, AimKind::Ability(Ability::ThrowVoice));
        assert_eq!(aim.at, me);
        frame(&mut app, &[EAST, EAST, ENTER]);
        assert_eq!(mode(&app), InputMode::Normal);
        let at = Pos::new(me.x + 2, me.y);
        assert_eq!(actions(&app), [Action::ThrowVoice(at)]);
    }

    #[test]
    fn single_stacks_and_empty_hands_need_no_screen() {
        use ascmearc_simulation::Positions;
        // The quarry's start, the trades' tools dropped and left behind: the player carries
        // nothing (no lantern either).
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "quarry", None).expect("run");
        for action in ascmearc_simulation::action::parse_actions("drop move:N").expect("actions") {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "bram-1".into())));
        // Nothing here and nothing carried: the actions are refused by the core, no screen.
        frame(&mut app, &[(KeyCode::Comma, ","), (KeyCode::KeyD, "d")]);
        assert!(names(&app).is_empty());
        assert_eq!(
            actions(&app),
            [
                Action::PickUp(Positions::default()),
                Action::Drop(Positions::default())
            ]
        );
    }

    /// The saved characters' names in `store`.
    fn saved(store: &SaveStore) -> Vec<String> {
        store.characters().into_iter().map(|c| c.id).collect()
    }

    /// A save folder of the test's own, `tag` naming it, emptied.
    fn save_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ascmearc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Pip, saved while his run went on beside another saved character, then dead: bleeding,
    /// unseen in the arena's dark corner, until he bleeds out (no fight waited out). The
    /// app's frame runs `on_end`.
    fn pip_dead(dir: &std::path::Path) -> (App, SaveStore) {
        let content = CONTENT.clone();
        let args = Args::parse_from(["ascmearc", "--save-dir", dir.to_str().expect("utf-8")]);
        let store = SaveStore::from_args(&args);
        let other =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
        store.save_run("tamsin-1", &other).expect("saved");
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "arena", None).expect("run");
        store.save_run("pip-1", &world).expect("saved");
        assert_eq!(saved(&store), ["pip-1", "tamsin-1"]);
        for _ in 0..5 {
            world.apply(&Action::Afflict("bleeding".into()));
        }
        for _ in 0..100 {
            if world.death().is_some() {
                break;
            }
            world.apply(&Action::Wait);
        }
        assert!(world.death().is_some(), "bled out");
        let game = Game::from_world(world, "pip-1".into());
        let client = Client::for_test(&args, content, Some(game)).with_saves(store.clone());
        let mut app = App::new(client);
        app.then.push(Client::on_end);
        app.update();
        (app, store)
    }

    #[test]
    fn death_opens_the_death_screen() {
        let dir = save_dir("death-screen");
        let (app, _) = pip_dead(&dir);
        assert_eq!(names(&app), [ScreenName::Death]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Permadeath: the dead character's save is gone, and only that one.
    #[test]
    fn death_deletes_only_that_characters_save() {
        let dir = save_dir("death-save");
        let (_, store) = pip_dead(&dir);
        assert_eq!(saved(&store), ["tamsin-1"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// It takes every key; gameplay sees none.
    #[test]
    fn the_death_screen_takes_every_key() {
        let dir = save_dir("death-keys");
        let (mut app, _) = pip_dead(&dir);
        frame(&mut app, &[WAIT, (KeyCode::KeyK, "k"), HELP]);
        assert_eq!(names(&app), [ScreenName::Death]);
        assert!(actions(&app).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Enter leaves the run for the main menu, which offers to continue as the other one.
    #[test]
    fn enter_on_the_death_screen_leads_to_the_main_menu() {
        let dir = save_dir("death-enter");
        let (mut app, store) = pip_dead(&dir);
        frame(&mut app, &[ENTER]);
        assert!(app.client.run().is_none());
        assert_eq!(names(&app), [ScreenName::Main]);
        assert_eq!(saved(&store), ["tamsin-1"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The frame's actions applied while the run lasts (Enter leaves it).
    fn apply_while_run(client: &mut Client) {
        if client.run().is_some() {
            apply_each(client);
        }
    }

    /// The quarry's player on the cart road, the showcase's ending place, saved; the app's frame
    /// applies actions while the run lasts and runs `on_end`. `dir` holds the saves and the
    /// graveyard (`config/`).
    fn on_the_cart_road(dir: &std::path::Path) -> (App, SaveStore) {
        let content = CONTENT.clone();
        let args = Args::parse_from(["ascmearc", "--save-dir", dir.to_str().expect("utf-8")]);
        let store = SaveStore::from_args(&args);
        let graves = crate::graveyard::GraveyardStore::at(dir.join("config"));
        std::fs::create_dir_all(dir.join("config")).expect("config");
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "quarry", None).expect("run");
        for action in
            ascmearc_simulation::action::parse_actions("move:W move:W*4").expect("actions")
        {
            world.apply(&action);
        }
        assert!(world.perception().departure().is_some());
        store.save_run("bram-1", &world).expect("saved");
        let game = Game::from_world(world, "bram-1".into());
        let client = Client::for_test(&args, content, Some(game))
            .with_saves(store.clone())
            .with_graveyard(graves);
        let mut app = App::new(client);
        app.then.push(apply_while_run);
        app.then.push(Client::on_end);
        (app, store)
    }

    /// [`on_the_cart_road`], gone: `<` and `y`.
    fn departed(dir: &std::path::Path) -> (App, SaveStore) {
        let (mut app, store) = on_the_cart_road(dir);
        frame(&mut app, &[(KeyCode::Comma, "<")]);
        frame(&mut app, &[(KeyCode::KeyY, "y")]);
        (app, store)
    }

    #[test]
    fn leaving_by_an_ending_asks_first_in_the_one_dialog() {
        let dir = save_dir("ending-asks");
        let (mut app, _) = on_the_cart_road(&dir);
        frame(&mut app, &[(KeyCode::Comma, "<")]);
        assert_eq!(names(&app), [ScreenName::Dialog]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Esc stays, and nothing was sent.
    #[test]
    fn esc_on_the_ending_dialog_stays() {
        let dir = save_dir("ending-stays");
        let (mut app, _) = on_the_cart_road(&dir);
        frame(&mut app, &[(KeyCode::Comma, "<")]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        assert!(actions(&app).is_empty());
        assert!(!app.game().world.run_over());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Ascmearc's run at Beorggeat, where leaving is offered: on its map, the run's start, or
    /// on the walk at the pass's far end, reached by dev actions (`descend`, then `goto` along
    /// the square's west side until leaving is offered).
    fn at_beorggeat(walk: bool) -> App {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "ascmearc", None).expect("run");
        if walk {
            world.apply(&Action::Descend);
            let o = ascmearc_simulation::chunk::Chunk::of(world.player_pos()).origin();
            let ys = o.y..o.y + ascmearc_simulation::chunk::CHUNK;
            let at =
                (ys.flat_map(|y| [o.x, o.x + 1].map(|x| format!("goto:{x},{y}")))).find(|goto| {
                    let action = ascmearc_simulation::action::parse_actions(goto).expect("goto");
                    world.apply(&action[0]);
                    world.perception().departure().is_some()
                });
            assert!(at.is_some(), "leaving is offered at the pass's far end");
        }
        assert!(world.perception().departure().is_some());
        app_with(content, Some(Game::from_world(world, "osk-1".into())))
    }

    /// A step out through the pass's far end on the walk asks the one dialog `<` asks, whose
    /// "leave" departs.
    #[test]
    fn stepping_out_through_the_pass_asks_to_leave() {
        let mut app = at_beorggeat(true);
        frame(&mut app, &[WEST]);
        frame(&mut app, &[(KeyCode::KeyY, "y")]);
        assert_eq!(actions(&app), [Action::Depart]);
    }

    /// On the map, travelling on from Beorggeat into the mountains it crosses asks the same.
    #[test]
    fn travelling_out_over_the_pass_on_the_map_asks_to_leave() {
        let mut app = at_beorggeat(false);
        frame(&mut app, &[WEST]);
        frame(&mut app, &[(KeyCode::KeyY, "y")]);
        assert_eq!(actions(&app), [Action::Depart]);
    }

    /// Staying (Esc) sends nothing: the run goes on, and no time passes.
    #[test]
    fn staying_at_the_pass_keeps_the_run_and_spends_no_time() {
        let mut app = at_beorggeat(true);
        app.then.push(apply_each);
        let before = app.game().world.time();
        frame(&mut app, &[WEST]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
        assert!(actions(&app).is_empty());
        assert!(!app.game().world.run_over());
        assert_eq!(app.game().world.time(), before);
    }

    #[test]
    fn yes_departs_and_opens_the_end_screen() {
        let dir = save_dir("ending-departs");
        let (app, _) = departed(&dir);
        assert_eq!(actions(&app), [Action::Depart]);
        assert_eq!(names(&app), [ScreenName::Ending]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn leaving_by_an_ending_deletes_the_save() {
        let dir = save_dir("ending-save");
        let (_, store) = departed(&dir);
        assert!(saved(&store).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Saving the ended run again writes nothing: it deletes instead.
    #[test]
    fn an_ended_run_is_never_written() {
        let dir = save_dir("ending-written");
        let (app, store) = departed(&dir);
        store
            .save_run("bram-1", &app.game().world)
            .expect("nothing to save");
        assert!(saved(&store).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The graveyard keeps one departed, a loss (no Stonebiter), and none of the fallen.
    #[test]
    fn leaving_by_an_ending_records_the_departed() {
        let dir = save_dir("ending-departed");
        let _ = departed(&dir);
        let text = std::fs::read_to_string(dir.join("config").join(crate::graveyard::FILE_NAME))
            .expect("the graveyard");
        let departed = crate::graveyard::parse_departed(&text);
        assert_eq!(departed.len(), 1, "{text}");
        assert_eq!(departed[0].ending, "the_cart_road");
        assert!(departed[0].loss(&CONTENT));
        assert!(
            crate::graveyard::parse(&text).is_empty(),
            "never buried: {text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// It takes every key; gameplay sees none.
    #[test]
    fn the_end_screen_takes_every_key() {
        let dir = save_dir("ending-keys");
        let (mut app, _) = departed(&dir);
        frame(&mut app, &[WAIT, HELP]);
        assert_eq!(names(&app), [ScreenName::Ending]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn enter_on_the_end_screen_leads_to_the_main_menu() {
        let dir = save_dir("ending-enter");
        let (mut app, _) = departed(&dir);
        frame(&mut app, &[ENTER]);
        assert!(app.client.run().is_none());
        assert_eq!(names(&app), [ScreenName::Main]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_characters_screen_resumes_or_deletes_a_saved_character() {
        let content = CONTENT.clone();
        let dir = std::env::temp_dir().join(format!("ascmearc-chars-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let args = Args::parse_from(["ascmearc", "--save-dir", dir.to_str().expect("utf-8")]);
        let store = SaveStore::from_args(&args);
        let spec: CharacterSpec = "dwarf,warrior".parse().expect("a character");
        for (id, name) in [("brakka-1", "Brakka"), ("hilde-1", "Hilde")] {
            let world = ascmearc_simulation::World::with_character_named(
                content.clone(),
                "showcase",
                None,
                Some(&spec),
                Some(name),
            )
            .expect("run");
            store.save_run(id, &world).expect("saved");
        }
        let capture = Args::parse_from(["ascmearc", "--capture", "unused.png"]);
        let client = Client::for_test(&capture, content, None).with_saves(store.clone());
        let mut app = App::new(client);
        app.update();
        // Continue, then Characters.
        frame(&mut app, &[DOWN, ENTER]);
        assert_eq!(names(&app), [ScreenName::Main, ScreenName::Characters]);
        // Delete the first one listed: the dialog asks first; Yes deletes, and the list shows
        // the one left.
        let first = store.characters()[0].id.clone();
        frame(&mut app, &[(KeyCode::Delete, "")]);
        assert_eq!(
            names(&app),
            [ScreenName::Main, ScreenName::Characters, ScreenName::Dialog]
        );
        frame(&mut app, &[(KeyCode::KeyY, "y")]);
        assert_eq!(names(&app), [ScreenName::Main, ScreenName::Characters]);
        let left: Vec<String> = store.characters().into_iter().map(|c| c.id).collect();
        assert_eq!(left.len(), 1);
        assert!(!left.contains(&first));
        // Enter resumes the one left, as itself.
        frame(&mut app, &[ENTER]);
        let game = app.game();
        assert_eq!(game.save_id, left[0]);
        assert!(names(&app).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn identifying_opens_the_description_of_the_stack_it_told_about() {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "traps", None).expect("run");
        for action in ascmearc_simulation::action::parse_actions("move:E pickup").expect("actions")
        {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        app.then.extend([apply_each, Client::show_identified]);
        // Read the scroll of identify: its list of the unidentified stacks.
        frame(&mut app, &[(KeyCode::KeyR, "r"), (KeyCode::KeyD, "d")]);
        assert_eq!(names(&app), [ScreenName::Identify]);
        // Choosing the first stack identifies it and opens its description over the map.
        frame(&mut app, &[(KeyCode::KeyA, "a")]);
        assert!(matches!(actions(&app).last(), Some(Action::Read { .. })));
        assert_eq!(names(&app), [ScreenName::Describe]);
        // Esc returns to the map.
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
    }

    /// The showcase beside the old hermit in the stairs nook (put there), the
    /// simulation applying what is chosen and the dialogue following it.
    fn beside_the_hermit() -> App {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
        for action in ascmearc_simulation::action::parse_actions("goto:77,17").expect("actions") {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        app.then
            .extend([apply_each, Client::converse, Client::show_identified]);
        app
    }

    #[test]
    fn chat_talks_to_the_one_beside_at_once() {
        let mut app = beside_the_hermit();
        frame(&mut app, &[(KeyCode::KeyC, "C")]);
        assert_eq!(actions(&app), [Action::Chat(Dir::SE)]);
        assert_eq!(names(&app), [ScreenName::Dialogue]);
    }

    #[test]
    fn a_topics_number_asks_and_the_dialogue_reopens_on_the_answer() {
        let mut app = beside_the_hermit();
        frame(&mut app, &[(KeyCode::KeyC, "C")]);
        frame(&mut app, &[(KeyCode::Digit6, "6")]);
        let ask = Action::Ask {
            dir: Dir::SE,
            topic: "stairs".into(),
        };
        assert_eq!(actions(&app).last(), Some(&ask));
        assert_eq!(names(&app), [ScreenName::Dialogue]);
        let game = app.game();
        let last = game.world.messages().iter().last().map(|m| m.text.clone());
        assert!(last.is_some_and(|m| m.contains("Five stairs")));
    }

    #[test]
    fn asking_takes_no_time() {
        let mut app = beside_the_hermit();
        frame(&mut app, &[(KeyCode::KeyC, "C")]);
        let turn = app.game().world.turn();
        frame(&mut app, &[(KeyCode::Digit6, "6")]);
        assert_eq!(app.game().world.turn(), turn);
    }

    /// His quest comes first: asking gives it, and the screen reopens with it as a topic still
    /// (now the reminder).
    #[test]
    fn asking_for_the_quest_gives_it_and_keeps_it_a_topic() {
        let mut app = beside_the_hermit();
        frame(&mut app, &[(KeyCode::KeyC, "C")]);
        frame(&mut app, &[(KeyCode::Digit1, "1")]);
        let given = Action::Ask {
            dir: Dir::SE,
            topic: "quest-rats".into(),
        };
        assert_eq!(actions(&app).last(), Some(&given));
        assert_eq!(names(&app), [ScreenName::Dialogue]);
        let game = app.game();
        let talk = last_talk(&game.last_outcome).expect("talk");
        let first = (talk.topics.iter()).find_map(|t| t.name.text(game.world.content()));
        assert_eq!(first.as_deref(), Some("Rats in the arena"));
        // The showcase's errand and the hermit's quest.
        assert_eq!(game.world.perception().quests().len(), 2);
    }

    #[test]
    fn esc_leaves_the_dialogue_and_the_next_press_is_gameplay() {
        let mut app = beside_the_hermit();
        frame(&mut app, &[(KeyCode::KeyC, "C")]);
        frame(&mut app, &[ESC, WAIT]);
        assert!(names(&app).is_empty());
        assert_eq!(actions(&app).last(), Some(&Action::Wait));
        assert_eq!(app.mode(), &InputMode::Normal);
    }

    /// A screen the player comes back to reads the run again: the dialogue beneath a
    /// dialog that acted shows the answer and the topics as they are now, not the ones it
    /// opened with (the pedlar's ware offered again after it was bought).
    #[test]
    fn the_screen_beneath_a_dialog_that_acted_shows_the_run_as_it_is_now() {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("run");
        // Beside the old hermit in the stairs nook (put there).
        let walk = "goto:77,17";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "tamsin-1".into())));
        app.then
            .extend([apply_each, Client::refresh_screens, Client::converse]);
        let shown = |app: &App| {
            let mut console = Console::default();
            console.resize(100, 30);
            let stack = app.client.screens();
            let (settings, bindings) = (Settings::default(), Bindings::default());
            stack.draw(
                &mut console,
                &settings,
                &bindings,
                &ParticleLimits::default(),
            );
            let console = &console;
            (0..30)
                .map(|y| (0..100).map(move |x| console.get(x, y).map_or(' ', |c| c.ch)))
                .map(String::from_iter)
                .collect::<Vec<_>>()
                .join("\n")
        };
        frame(&mut app, &[(KeyCode::KeyC, "C")]);
        assert_eq!(names(&app), [ScreenName::Dialogue]);
        // The dialogue as it was before a deal: a ware for sale that the run no longer has,
        // and over it the dialog that asks (here about the stairs).
        let game = app.game();
        let mut stale = last_talk(&game.last_outcome).expect("talk").clone();
        stale.topics.push(ascmearc_simulation::world::TopicView {
            id: "wares".into(),
            name: ascmearc_simulation::world::TopicName::Line(
                "dialogue:ascmearc.pedlar.offer_name".into(),
            ),
            price: Some(340),
            items: None,
            ware: Some(ascmearc_simulation::lang::Arg::text("A ring")),
        });
        let screen = Screen::Dialogue(DialogueScreen::new(Some(&stale), &game.world.perception()));
        let ask = Action::Ask {
            dir: Dir::SE,
            topic: "stairs".into(),
        };
        let dialog = Dialog::new("The old hermit", "Ask?").accept("Ask", ask.clone());
        let stack = app.client.screens_mut();
        *stack.screens.last_mut().expect("the dialogue") = screen;
        stack
            .screens
            .push(Screen::Dialog(DialogScreen::new(dialog)));
        assert!(shown(&app).contains("Ask?"));
        // The dialog acts and closes; the dialogue beneath is the top again, read anew.
        frame(&mut app, &[ENTER]);
        assert_eq!(actions(&app).last(), Some(&ask));
        assert_eq!(names(&app), [ScreenName::Dialogue]);
        let text = shown(&app);
        assert!(text.contains("Five stairs"), "the answer: {text}");
        assert!(
            !text.contains("Your wares"),
            "the topics as they are: {text}"
        );
    }

    #[test]
    fn chat_refuses_with_no_one_beside_acts_on_one_and_asks_among_several() {
        const CHAT: (KeyCode, &str) = (KeyCode::KeyC, "C");
        let mode = |app: &App| *app.mode();
        // No one beside: the rules say so at once.
        let mut app = app(true);
        frame(&mut app, &[CHAT]);
        assert_eq!(actions(&app), [Action::Chat(Dir::N)]);
        assert_eq!(mode(&app), InputMode::Normal);
        // One: talked to at once.
        let mut app = thief_after("ally:panther");
        let [one] = ways_to_creatures(&app)[..] else {
            panic!("one ally beside");
        };
        frame(&mut app, &[CHAT]);
        assert_eq!(actions(&app), [Action::Chat(one)]);
        // Two: which way is asked.
        let mut app = thief_after("ally:panther:2");
        frame(&mut app, &[CHAT]);
        assert_eq!(mode(&app), InputMode::Way(Ask::Beside(Beside::Chat)));
        frame(&mut app, &[EAST]);
        assert_eq!(actions(&app), [Action::Chat(Dir::E)]);
        assert!(names(&app).is_empty());
    }

    const UP: (KeyCode, &str) = (KeyCode::ArrowUp, "");
    const YES: (KeyCode, &str) = (KeyCode::KeyY, "y");
    const NO: (KeyCode, &str) = (KeyCode::KeyN, "n");

    fn saves_sent(app: &App) -> Vec<SaveCommand> {
        let saves = app.client.save_commands();
        saves.read().copied().collect()
    }

    #[test]
    fn quit_from_pause_asks_first_and_saves_on_yes() {
        let mut app = app(true);
        // Quit is the last row: Esc, Up (wraps to Quit), Enter opens the dialog, nothing is saved.
        frame(&mut app, &[ESC, UP, ENTER]);
        assert_eq!(names(&app), [ScreenName::Pause, ScreenName::Dialog]);
        frame(&mut app, &[]);
        assert!(saves_sent(&app).is_empty());
        // Enter takes the default, No; Esc and n cancel too. The pause menu is as it was.
        for answer in [ENTER, ESC, NO] {
            frame(&mut app, &[answer]);
            assert_eq!(names(&app), [ScreenName::Pause]);
            assert!(saves_sent(&app).is_empty());
            frame(&mut app, &[ENTER]);
            assert_eq!(names(&app), [ScreenName::Pause, ScreenName::Dialog]);
        }
        frame(&mut app, &[YES]);
        assert_eq!(saves_sent(&app), [SaveCommand::SaveAndQuit]);
        assert_eq!(names(&app), [ScreenName::Pause]);
    }

    #[test]
    fn held_keys_never_confirm() {
        let mut app = app(true);
        frame(&mut app, &[ESC, UP, ENTER]);
        assert_eq!(names(&app), [ScreenName::Pause, ScreenName::Dialog]);
        let mut held = key(YES.0, YES.1);
        held.repeat = true;
        app.client.key(held);
        app.update();
        assert_eq!(names(&app), [ScreenName::Pause, ScreenName::Dialog]);
        assert!(saves_sent(&app).is_empty());
    }

    #[test]
    fn q_does_nothing_unless_bound_and_then_asks() {
        const Q: (KeyCode, &str) = (KeyCode::KeyQ, "Q");
        let mut app = app(true);
        frame(&mut app, &[Q]);
        assert!(names(&app).is_empty());
        assert!(saves_sent(&app).is_empty());
        app.client.bindings_mut().0.push((
            crate::input::KeyBinding::Char("Q".into()),
            crate::input::KeyCommand::Quit,
        ));
        frame(&mut app, &[Q]);
        assert_eq!(names(&app), [ScreenName::Dialog]);
        frame(&mut app, &[NO]);
        assert!(names(&app).is_empty());
        assert!(saves_sent(&app).is_empty());
        frame(&mut app, &[Q]);
        frame(&mut app, &[YES]);
        assert!(names(&app).is_empty());
        assert_eq!(saves_sent(&app), [SaveCommand::SaveAndQuit]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn main_menu_quit_asks_first() {
        let mut app = app(false);
        // Quit is the last row of the main menu.
        frame(&mut app, &[UP, ENTER]);
        assert_eq!(names(&app), [ScreenName::Main, ScreenName::Dialog]);
        frame(&mut app, &[ESC]);
        assert_eq!(names(&app), [ScreenName::Main]);
        frame(&mut app, &[ENTER]);
        frame(&mut app, &[YES]);
        assert!(app.quit);
    }

    /// An app in a run of `game` with the system that tells the story as a run begins.
    fn story_app(game: Game) -> App {
        let mut app = app_with(CONTENT.clone(), Some(game));
        app.then.push(Client::on_run_start);
        app
    }

    /// A kitted dwarf warrior's run, so with a story.
    fn kitted() -> ascmearc_simulation::World {
        let spec: CharacterSpec = "dwarf,warrior".parse().expect("a character");
        ascmearc_simulation::World::start_run(
            CONTENT.clone(),
            "showcase",
            Some(3),
            Some(&spec),
            None,
            true,
        )
        .expect("run")
    }

    #[test]
    fn the_story_opens_once_as_a_new_run_begins() {
        let args = Args::parse_from(["ascmearc", "--capture", "unused.png"]);
        let store = SaveStore::from_args(&args);
        let spec: CharacterSpec = "dwarf,warrior".parse().expect("a character");
        let game = Game::new_run(CONTENT.clone(), &store, "showcase", None, Some(&spec), None);
        let mut app = story_app(game.expect("starts"));
        frame(&mut app, &[]);
        assert_eq!(names(&app), [ScreenName::Story]);
        // The page keys do not turn it: it is no page yet.
        frame(&mut app, &[(KeyCode::Digit1, "1")]);
        assert_eq!(names(&app), [ScreenName::Story]);
        frame(&mut app, &[ENTER]);
        assert!(names(&app).is_empty());
        for _ in 0..3 {
            frame(&mut app, &[]);
        }
        assert!(names(&app).is_empty(), "once");
        // Page 8 reads it again, from another page.
        frame(&mut app, &[(KeyCode::KeyI, "i"), (KeyCode::Digit8, "8")]);
        assert_eq!(names(&app), [ScreenName::Story]);
        frame(&mut app, &[ESC]);
        assert!(names(&app).is_empty());
    }

    #[test]
    fn a_resumed_run_opens_nothing() {
        let resumed = Game::from_world(kitted(), "dagny-1".into());
        let mut app = story_app(resumed);
        frame(&mut app, &[]);
        assert!(names(&app).is_empty(), "never on Continue or Resume");
    }

    /// The arena app's console width: narrow, so that a turn of the fight says more than its
    /// message line holds whoever happens to strike whom.
    const ARENA_COLS: u32 = 40;

    /// An app in the arena while its fight goes on (ten turns in, everything said so far read),
    /// applying actions and waiting at `--more--` like the game, its console [`ARENA_COLS`] by 24.
    fn arena_app() -> App {
        let content = CONTENT.clone();
        let mut world =
            ascmearc_simulation::World::new(content.clone(), "arena", None).expect("run");
        for _ in 0..6 {
            world.apply(&Action::Wait);
        }
        let mut app = app_with(content, Some(Game::from_world(world, "pip-1".into())));
        app.console = Some((ARENA_COLS, 24));
        app.then.extend([apply_each, |client: &mut Client| {
            client.wait_at_more(ARENA_COLS)
        }]);
        app
    }

    fn mode(app: &App) -> InputMode {
        *app.mode()
    }

    #[test]
    fn more_waits_for_its_keys_and_nothing_else_acts_meanwhile() {
        const SPACE: (KeyCode, &str) = (KeyCode::Space, "");
        let mut app = arena_app();
        // A turn of the fight says more than the message line holds at once.
        while mode(&app) == InputMode::Normal && actions(&app).len() < 30 {
            frame(&mut app, &[WAIT]);
        }
        let waited = actions(&app).len();
        assert_eq!(mode(&app), InputMode::More(0));
        let stops = {
            let (game, bindings) = (app.game(), Bindings::default());
            super::super::more::stops(game, ARENA_COLS, &bindings)
        };
        assert!(stops >= 1, "{stops} stops");
        // Other keys do nothing: no move, no wait, no screen.
        frame(
            &mut app,
            &[(KeyCode::Numpad2, "2"), WAIT, HELP, (KeyCode::KeyV, "v")],
        );
        assert_eq!(actions(&app).len(), waited);
        assert!(names(&app).is_empty());
        assert_eq!(mode(&app), InputMode::More(0));
        // A held key's repeats never turn a page.
        app.client.key(KeyInput {
            repeat: true,
            ..key(SPACE.0, SPACE.1)
        });
        app.update();
        assert_eq!(mode(&app), InputMode::More(0));
        // Space shows the next page, up to the last, which waits for nothing.
        for page in 0..stops {
            assert_eq!(mode(&app), InputMode::More(page));
            frame(&mut app, &[SPACE]);
        }
        assert_eq!(mode(&app), InputMode::Normal);
        // Play goes on, until a turn says too much again; Esc skips the rest of its messages
        // without opening the pause menu.
        frame(&mut app, &[WAIT]);
        assert_eq!(actions(&app).len(), waited + 1);
        while mode(&app) == InputMode::Normal && actions(&app).len() < 60 {
            frame(&mut app, &[WAIT]);
        }
        assert_eq!(mode(&app), InputMode::More(0));
        frame(&mut app, &[ESC]);
        assert_eq!(mode(&app), InputMode::Normal);
        assert!(names(&app).is_empty());
    }

    #[test]
    fn the_message_history_opens_with_its_key_and_closes_with_it() {
        let mut app = app(true);
        frame(&mut app, &[(KeyCode::KeyV, "v")]);
        assert_eq!(names(&app), [ScreenName::Messages]);
        frame(&mut app, &[(KeyCode::KeyV, "v")]);
        assert!(names(&app).is_empty());
    }
}
