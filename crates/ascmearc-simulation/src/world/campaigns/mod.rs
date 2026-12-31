//! The campaigns' places and people, end to end.

cfg_if! {
    if #[cfg(test)] {
        mod ascmearc_encounter_tests;
        mod ascmearc_tests;
        mod ceaptun_quest_tests;
        mod ceaptun_statues_tests;
        mod ceaptun_tests;
        mod crystal_guardian_tests;
        mod deep_gnome_tests;
        mod drawn_entrance_tests;
        mod drytorr_folk_tests;
        mod drytorr_tests;
        mod ducal_ring_tests;
        mod druid_quest_tests;
        mod gnome_letter_tests;
        mod hellegeat_tests;
        mod heretogaburg_gate_tests;
        mod hild_welcome_tests;
        mod holtwic_tests;
        mod lictun_mausoleum_tests;
        mod lictun_tests;
        mod lytelscraef_mouth_tests;
        mod organist_tests;
        mod pit_warden_tests;
        mod scriptorium_tests;
        mod skeul_hir_tests;
        mod steading_folk_tests;
        mod wizard_towers_tests;
        mod temple_faith_tests;
        mod wynflaed_quest_tests;
    }
}
