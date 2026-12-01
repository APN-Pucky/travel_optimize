mod compare;
mod data_management;
mod editor;
mod parameters;
mod results;
mod sensitivity;
mod sidebar;

use leptos::prelude::*;

use crate::state::{AppState, Notice, Tab};

#[component]
pub fn Shell() -> impl IntoView {
    let state = use_context::<AppState>().expect("AppState should be provided");

    let tab_button = move |tab: Tab, label: &'static str| {
        let is_active = move || state.active_tab.get() == tab;
        view! {
            <button
                class="tab-button"
                class:active=is_active
                on:click=move |_| state.active_tab.set(tab)
            >
                {label}
            </button>
        }
    };

    view! {
        <div class="app-shell">
            <header class="app-header">
                <h1>
                    "Travel Optimizer "
                    <span class="tagline">"compare multimodal itineraries by cost, time & risk"</span>
                </h1>
                <div class="header-actions">
                    <ThemeToggle state=state />
                </div>
            </header>

            <nav class="tabs">
                {tab_button(Tab::Editor, "Itineraries")}
                {tab_button(Tab::Results, "Results & charts")}
                {tab_button(Tab::Sensitivity, "Sensitivity")}
                {tab_button(Tab::Compare, "Compare journeys")}
                {tab_button(Tab::Parameters, "Parameters")}
                {tab_button(Tab::DataManagement, "Data")}
            </nav>

            <Show when=move || state.notice.get().is_some()>
                {move || {
                    state
                        .notice
                        .get()
                        .map(|notice| {
                            let text = match notice {
                                Notice::Info(text) => text,
                                Notice::Error(text) => text,
                            };
                            view! {
                                <div class="error-banner">
                                    {text} " "
                                    <button
                                        class="btn small"
                                        on:click=move |_| state.dismiss_notice()
                                    >
                                        "Dismiss"
                                    </button>
                                </div>
                            }
                        })
                }}
            </Show>

            <main class="app-main">
                <aside class="sidebar">
                    <sidebar::JourneySidebar state=state />
                </aside>
                <section class="content">
                    {move || match state.active_tab.get() {
                        Tab::Editor => view! { <editor::ItineraryEditor state=state /> }.into_any(),
                        Tab::Results => view! { <results::ResultsDashboard state=state /> }.into_any(),
                        Tab::Sensitivity => view! { <sensitivity::SensitivityPanel state=state /> }.into_any(),
                        Tab::Compare => view! { <compare::ComparePanel state=state /> }.into_any(),
                        Tab::Parameters => view! { <parameters::ParametersPanel state=state /> }.into_any(),
                        Tab::DataManagement => view! { <data_management::DataManagementPanel state=state /> }.into_any(),
                    }}
                </section>
            </main>
        </div>
    }
}

#[component]
fn ThemeToggle(state: AppState) -> impl IntoView {
    use crate::state::ThemePref;
    let make_btn = move |pref: ThemePref, label: &'static str| {
        let is_active = move || state.theme.get() == pref;
        view! {
            <button class:active=is_active on:click=move |_| state.theme.set(pref)>
                {label}
            </button>
        }
    };
    view! {
        <div class="theme-toggle">
            {make_btn(ThemePref::Light, "Light")}
            {make_btn(ThemePref::System, "Auto")}
            {make_btn(ThemePref::Dark, "Dark")}
        </div>
    }
}
