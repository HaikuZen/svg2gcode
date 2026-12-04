#![cfg_attr(not(test), deny(unused_crate_dependencies))]

use std::{
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

use base64::Engine;
use g_code::{
    emit::{FormatOptions, format_gcode_fmt},
    parse::snippet_parser,
};
use getrandom as _; // activate wasm_js backend for wasm32-unknown-unknown
use js_sys::Date;
use log::Level;
use roxmltree::{Document, ParsingOptions};
use svg2gcode::{
    Machine, check_bed_bounds, config::BedCheck, layers_bounds, svg_to_gcode_layers,
    svg_to_gcode_with_bounds,
};
use svg2star::{
    lower::{ConversionOptions, svg_to_turtle},
    turtle::{CoordinateSystem, SvgPreviewTurtle, svg_to_layer_previews},
};
use yew::prelude::*;

mod forms;
mod state;
mod ui;
mod util;

use forms::{ImportExportModal, SettingsForm, SvgForm};
use state::{AppState, FormState};
use ui::{Button, ButtonGroup, ButtonStyle, Card, HyperlinkButton, Icon, IconName};
use util::{open_svg_in_new_tab, prompt_download};
use yewdux::{YewduxRoot, prelude::use_store, use_dispatch};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

#[function_component(App)]
fn app() -> Html {
    let generating = use_state_eq(|| false);
    let generating_setter = generating.setter();

    let form_dispatch = use_dispatch::<FormState>();
    let (app_store, app_dispatch) = use_store::<AppState>();

    // TODO: come up with a less awkward way to do this.
    // Having separate stores is somewhat of an anti-pattern in Redux,
    // but there's no easy way to do hydration after the app state is
    // restored from local storage.
    let upgraded_settings_and_hydrated_form = use_state(|| false);
    if !*upgraded_settings_and_hydrated_form {
        app_dispatch.reduce_mut(|app| {
            if app.settings.try_upgrade().is_err() {
                unreachable!("No breaking upgrades yet!")
            }
            let hydrated_form_state = FormState::from(&app_store.settings);
            form_dispatch.reduce_mut(|state| *state = hydrated_form_state);
        });
        upgraded_settings_and_hydrated_form.set(true);
    }

    let generate_disabled = *generating || app_store.svgs.is_empty();
    let generate_onclick = {
        let app_store = app_store.clone();
        Callback::from(move |_| {
            generating_setter.set(true);
            let settings = &app_store.settings;
            let split = settings.conversion.inner.split_by_color;
            let format = |program: &[g_code::emit::Token<'_>]| {
                let mut acc = String::new();
                format_gcode_fmt(
                    program,
                    FormatOptions {
                        checksums: settings.postprocess.checksums,
                        line_numbers: settings.postprocess.line_numbers,
                        newline_before_comment: settings.postprocess.newline_before_comment,
                        ..Default::default()
                    },
                    &mut acc,
                )
                .unwrap();
                acc
            };

            let mut bed_messages = vec![];
            let mut empty_messages = vec![];
            // (path, g-code) for every file to download
            let mut files: Vec<(PathBuf, String)> = vec![];
            let in_folder = |name: String| {
                if app_store.svgs.len() > 1 {
                    PathBuf::from("svg2gcode_output").join(name)
                } else {
                    PathBuf::from(name)
                }
            };

            for svg in &app_store.svgs {
                let options = ConversionOptions {
                    dimensions: svg.dimensions,
                };

                let machine = Machine::new(
                    app_store.settings.machine.supported_functionality.clone(),
                    app_store
                        .settings
                        .machine
                        .tool_on_sequence
                        .as_deref()
                        .map(snippet_parser)
                        .transpose()
                        .unwrap(),
                    app_store
                        .settings
                        .machine
                        .tool_off_sequence
                        .as_deref()
                        .map(snippet_parser)
                        .transpose()
                        .unwrap(),
                    app_store
                        .settings
                        .machine
                        .begin_sequence
                        .as_deref()
                        .map(snippet_parser)
                        .transpose()
                        .unwrap(),
                    app_store
                        .settings
                        .machine
                        .end_sequence
                        .as_deref()
                        .map(snippet_parser)
                        .transpose()
                        .unwrap(),
                );
                let document = Document::parse_with_options(
                    svg.content.as_str(),
                    ParsingOptions {
                        allow_dtd: true,
                        ..Default::default()
                    },
                )
                .unwrap();

                let stem = Path::new(svg.filename.as_str())
                    .file_stem()
                    .map_or_else(|| "output".to_owned(), |s| s.to_string_lossy().into_owned());

                // Convert, then check the whole drawing against the bed before keeping any file.
                let (outputs, bounds) = if split {
                    let layers =
                        svg_to_gcode_layers(&document, &settings.conversion, options, machine);
                    let bounds = layers_bounds(&layers);
                    let outputs = layers
                        .iter()
                        .map(|layer| {
                            (
                                in_folder(format!("{stem}.{}.gcode", layer.key.name())),
                                format(&layer.program),
                            )
                        })
                        .collect::<Vec<_>>();
                    (outputs, bounds)
                } else {
                    let (program, bounds) =
                        svg_to_gcode_with_bounds(&document, &settings.conversion, options, machine);
                    (
                        vec![(in_folder(format!("{stem}.gcode")), format(&program))],
                        bounds,
                    )
                };

                if let Err(out_of_bounds) = check_bed_bounds(bounds, settings.machine.bed_size) {
                    match settings.machine.bed_check {
                        BedCheck::Error => {
                            bed_messages.push(format!(
                                "{}: {out_of_bounds}. Skipped, no G-Code was generated.",
                                svg.filename
                            ));
                            continue;
                        }
                        BedCheck::Warn => {
                            log::warn!("{}: {out_of_bounds}", svg.filename);
                            bed_messages
                                .push(format!("Warning for {}: {out_of_bounds}.", svg.filename));
                        }
                    }
                }
                if split && outputs.is_empty() {
                    empty_messages.push(format!(
                        "{}: nothing to draw. Try \"Draw outlines of filled shapes\".",
                        svg.filename
                    ));
                }
                files.extend(outputs);
            }

            let mut messages = vec![];
            if !bed_messages.is_empty() {
                messages.push(format!(
                    "The drawing does not fit on the machine's bed.\n\n{}\n\nAdjust the bed size, origin, or fit to area in Settings.",
                    bed_messages.join("\n\n")
                ));
            }
            messages.extend(empty_messages);
            if !messages.is_empty()
                && let Some(window) = web_sys::window()
            {
                let _ = window.alert_with_message(&messages.join("\n\n"));
            }

            match files.as_slice() {
                [] => {}
                [(path, gcode)] if !split => prompt_download(path, gcode.as_bytes()),
                files => {
                    let mut zip = ZipWriter::new(Cursor::new(vec![]));
                    let opts =
                        SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
                    if app_store.svgs.len() > 1 {
                        zip.add_directory("svg2gcode_output", opts).unwrap();
                    }
                    for (path, gcode) in files {
                        zip.start_file(path.to_string_lossy(), opts).unwrap();
                        zip.write_all(gcode.as_bytes()).unwrap();
                    }
                    zip.set_comment(format!(
                        "Created with svg2gcode: https://sameer.github.io/svg2gcode/\n{}",
                        env!("CARGO_PKG_DESCRIPTION")
                    ))
                    .expect("can set comment");
                    let output = zip.finish().unwrap();
                    let name = if app_store.svgs.len() == 1 {
                        let stem = Path::new(app_store.svgs[0].filename.as_str())
                            .file_stem()
                            .map_or_else(|| "output".into(), |s| s.to_string_lossy());
                        format!("{stem}_by_color.zip")
                    } else {
                        format!(
                            "svg2gcode_bulk_download_{}.zip",
                            Date::new_0().to_iso_string()
                        )
                    };
                    prompt_download(name, output.get_ref());
                }
            }

            generating_setter.set(false);
        })
    };

    html! {
        <div class="container">
            <div class={classes!("column")}>
                <h1>
                    { "svg2gcode" }
                </h1>
                <p>
                    { env!("CARGO_PKG_DESCRIPTION") }
                </p>
                <SvgForm/>
                <ButtonGroup>
                    <Button
                        title="Generate G-Code"
                        style={ButtonStyle::Primary}
                        loading={*generating}
                        icon={
                            html_nested! (
                                <Icon name={IconName::Download} />
                            )
                        }
                        disabled={generate_disabled}
                        onclick={generate_onclick}
                    />
                    <HyperlinkButton
                        title="Settings"
                        style={ButtonStyle::Default}
                        icon={IconName::Edit}
                        href="#settings"
                    />
                </ButtonGroup>
                <div class={classes!("card-container", "columns")}>
                    {
                        for app_store.svgs.iter().enumerate().map(|(i, svg)| {
                            let svg_base64 = base64::engine::general_purpose::STANDARD_NO_PAD.encode(svg.content.as_bytes());
                            let config = &app_store.settings.conversion.inner;
                            let (preview_svg, layer_previews) = Document::parse_with_options(
                                svg.content.as_str(),
                                ParsingOptions { allow_dtd: true, ..Default::default() },
                            )
                            .ok()
                            .map_or_default(|doc| {
                                let options = ConversionOptions { dimensions: svg.dimensions };
                                if config.split_by_color {
                                    svg_to_layer_previews(&doc, config, options)
                                } else {
                                    let preview = svg_to_turtle(&doc, config, options, SvgPreviewTurtle::default(), CoordinateSystem::YUp).into_preview();
                                    (preview, vec![])
                                }
                            });
                            let layers_body = (!layer_previews.is_empty()).then(|| html_nested!{
                                <div>
                                    <p class="text-center"><small>{format!("{} files, in plotting order", layer_previews.len())}</small></p>
                                    <div class={classes!("columns", "layer-previews")}>
                                        { for layer_previews.into_iter().enumerate().map(|(n, layer)| {
                                            let swatch = layer.key.color().map_or_else(
                                                || "background: repeating-linear-gradient(45deg, #ccc 0 3px, #fff 3px 6px)".to_owned(),
                                                |color| format!("background: {color}"),
                                            );
                                            let title = if layer.source_colors.len() > 1 {
                                                format!(
                                                    "{}, {} paths from {}",
                                                    layer.key,
                                                    layer.paths,
                                                    layer.source_colors.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
                                                )
                                            } else {
                                                format!("{}, {} paths", layer.key, layer.paths)
                                            };
                                            let src = format!(
                                                "data:image/svg+xml;base64,{}",
                                                base64::engine::general_purpose::STANDARD_NO_PAD.encode(layer.svg.as_bytes()),
                                            );
                                            let open = {
                                                let bytes = layer.svg.into_bytes();
                                                Callback::from(move |_: MouseEvent| open_svg_in_new_tab(&bytes))
                                            };
                                            html!{
                                                <div class={classes!("column", "col-3", "col-sm-4", "col-xs-6")} title={title.clone()}>
                                                    <img class="img-responsive" style="cursor:pointer; border: 1px solid #e7e9ed" src={src} alt={title} onclick={open} />
                                                    <p class="text-center text-ellipsis">
                                                        <small>
                                                            <span style={format!("display:inline-block; width:0.8em; height:0.8em; margin-right:0.3em; vertical-align:middle; border:1px solid #888; {swatch}")}></span>
                                                            {format!("{}. {}", n + 1, layer.key)}
                                                            <br/>
                                                            {format!("{} paths", layer.paths)}
                                                        </small>
                                                    </p>
                                                </div>
                                            }
                                        }) }
                                    </div>
                                </div>
                            });
                            let preview_svg_base64 = base64::engine::general_purpose::STANDARD_NO_PAD.encode(preview_svg.as_bytes());
                            let open_preview = {
                                let bytes = preview_svg.into_bytes();
                                Callback::from(move |_: MouseEvent| open_svg_in_new_tab(&bytes))
                            };
                            let remove_svg_onclick = app_dispatch.reduce_mut_callback(move |app| {
                                app.svgs.remove(i);
                            });
                            let footer = html!{
                                <Button
                                    title="Remove"
                                    style={ButtonStyle::Primary}
                                    icon={
                                        html_nested!(
                                            <Icon name={IconName::Delete} />
                                        )
                                    }
                                    onclick={remove_svg_onclick}
                                />
                            };
                            html!{
                                <div class={classes!("column", "col-6", "col-xs-12")}>
                                    <Card
                                        title={svg.filename.clone()}
                                        img={html_nested!(
                                            <div class={classes!("columns", "preview-columns")}>
                                                <div class="column col-5">
                                                    <p class="text-center"><small>{"Original"}</small></p>
                                                    <img class="img-responsive" src={format!("data:image/svg+xml;base64,{svg_base64}")} alt={svg.filename.clone()} />
                                                </div>
                                                <div class="divider-vert"></div>
                                                <div class="column col-5">
                                                    <p class="text-center"><small>{"Toolpath Preview"}</small></p>
                                                    <img class="img-responsive" style="cursor:pointer" src={format!("data:image/svg+xml;base64,{preview_svg_base64}")} alt="toolpath preview" onclick={open_preview} />
                                                </div>
                                            </div>
                                        )}
                                        body={layers_body}
                                        footer={footer}
                                    />
                                </div>
                            }
                        })
                    }
                </div>
                <SettingsForm/>
                <ImportExportModal/>
            </div>
            <div class={classes!("text-right", "column")}>
                <p>
                    { "See the project " }
                    <a href={env!("CARGO_PKG_REPOSITORY")}>
                        { "on GitHub" }
                    </a>
                    {" for support" }
                </p>
            </div>
        </div>
    }
}

#[function_component(AppContainer)]
fn app_container() -> Html {
    html! {
        <YewduxRoot>
            <App/>
        </YewduxRoot>
    }
}

fn main() {
    wasm_logger::init(wasm_logger::Config::new(Level::Info));
    yew::Renderer::<AppContainer>::new().render();
}
