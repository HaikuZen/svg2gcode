//! Longer help for settings that need more than a one-line description.

use yew::prelude::*;

use crate::ui::Help;

/// Help for [`super::inputs::SelectorFilterInput`].
#[function_component(SelectorFilterHelp)]
pub fn selector_filter_help() -> Html {
    let examples = [
        (
            ":not(#background)",
            "Skip the element with id \"background\".",
        ),
        (
            "#layer1 *",
            "Only convert what is inside the element with id \"layer1\".",
        ),
        (
            ":not(g#hidden *)",
            "Skip everything inside the group with id \"hidden\".",
        ),
        (
            ":not([fill=\"#ffffff\"])",
            "Skip white-filled shapes (with \"Draw outlines of filled shapes\").",
        ),
        (
            ":not(.guide, .cut)",
            "Skip elements with class \"guide\" or \"cut\".",
        ),
        (
            ":not([d^=\" M 0.00 0.00 L 683.00 0.00\"])",
            "Skip the path whose data starts with this text, i.e. a page-sized background.",
        ),
    ];

    html! {
        <Help title="How to use the selector filter">
            <p>
                {"Only SVG elements matching this CSS selector are converted. Use "}
                <code>{":not(...)"}</code>
                {" to convert everything except what you list."}
            </p>
            <table>
                { for examples.iter().map(|(selector, meaning)| html! {
                    <tr><td><code>{ *selector }</code></td><td>{ *meaning }</td></tr>
                }) }
            </table>
            <p><strong>{"Finding what to target"}</strong></p>
            <ul>
                <li>{"In Inkscape, open Edit › XML Editor (Ctrl+Shift+X) and click a shape to see its id, class and attributes."}</li>
                <li>{"In a browser, open the SVG file, right-click a shape and choose Inspect."}</li>
                <li>{"Shapes from image tracing usually have no id. Match them by an attribute instead, such as "}<code>{"[fill=...]"}</code>{" or the start of their path data with "}<code>{"[d^=...]"}</code>{"."}</li>
                <li>{"Ids containing special characters need a backslash before them. For example, the id \"#fafafcff\" is written "}<code>{"#\\#fafafcff"}</code>{"."}</li>
            </ul>
            <p><strong>{"Supported"}</strong></p>
            <ul>
                <li>{"Tag names, "}<code>{"#id"}</code>{", "}<code>{".class"}</code>{", "}<code>{"*"}</code></li>
                <li>{"Attributes: "}<code>{"[a]"}</code>{" "}<code>{"[a=v]"}</code>{" "}<code>{"[a^=v]"}</code>{" starts with, "}<code>{"[a$=v]"}</code>{" ends with, "}<code>{"[a*=v]"}</code>{" contains"}</li>
                <li>{"Inside "}<code>{"a b"}</code>{", directly inside "}<code>{"a > b"}</code>{", and lists "}<code>{"a, b"}</code></li>
                <li><code>{":not()"}</code>{", "}<code>{":is()"}</code>{" and "}<code>{":has()"}</code></li>
            </ul>
            <p>{"Not supported: "}<code>{":first-child"}</code>{", "}<code>{":nth-child()"}</code>{", "}<code>{"+"}</code>{" and "}<code>{"~"}</code>{"."}</p>
            <p>{"Leave the field empty to convert everything. An invalid selector is marked in red and Save stays disabled until it is fixed."}</p>
        </Help>
    }
}

/// Help for [`super::inputs::MinShapeSizeInput`] and [`super::inputs::SimplifyInput`].
#[function_component(CleanupHelp)]
pub fn cleanup_help() -> Html {
    html! {
        <Help title="How to use minimum shape size and simplify">
            <p>{"Both clean up drawings that have more detail than a pen can draw, such as images traced into SVG. Sizes are in millimeters on paper, after any scaling, so the same values work at any print size."}</p>
            <p><strong>{"Minimum shape size"}</strong></p>
            <ul>
                <li>{"Skips each separate line whose width and height are both smaller than this. Each outline of a shape counts as one line, including the outlines of holes inside it."}</li>
                <li>{"Use it to remove dithering specks and noise, which otherwise plot as many short, meaningless strokes."}</li>
                <li>{"Try 1–3 mm. Values that are too large also remove real small details, such as the dots on an \"i\" or punctuation."}</li>
            </ul>
            <p><strong>{"Simplify"}</strong></p>
            <ul>
                <li>{"Removes points while keeping every line within this distance of the original. Corners and the overall shape are kept."}</li>
                <li>{"Use it to remove tracing wobble. G-Code files become much smaller and plotting is smoother and faster."}</li>
                <li>{"Try about your pen width: 0.2–0.3 mm for a 0.3–0.5 mm pen. Larger values make curves look angular."}</li>
                <li>{"Simplified lines are straight segments only, so \"Enable circular interpolation\" has no effect on them."}</li>
                <li>{"Neighbouring shapes are simplified separately, so a shared edge can come out as two lines slightly apart. Use a smaller value if that shows."}</li>
            </ul>
            <p><strong>{"For traced images"}</strong></p>
            <ul>
                <li>{"Tick \"Draw outlines of filled shapes\", then start with a minimum shape size of 2 mm and simplify at 0.3 mm."}</li>
                <li>{"Save, compare the toolpath preview with the original, and adjust."}</li>
            </ul>
        </Help>
    }
}

/// Help for splitting output by color.
#[function_component(ColorLayersHelp)]
pub fn color_layers_help() -> Html {
    html! {
        <Help title="How to split output by color">
            <p>{"Splitting makes one G-Code file per color, so you can plot each with a different pen, changing pens between files. The files are downloaded together as a zip and named after their color, such as "}<code>{"poster.pen1-000000.gcode"}</code>{"."}</p>
            <ul>
                <li>{"A path's color is its stroke color, or its fill color when \"Draw outlines of filled shapes\" is ticked. Paths with a gradient or pattern go into an \"other\" file."}</li>
                <li>{"Files are ordered from the lightest color to the darkest. Plotting in that order keeps dark ink from smudging into light ink."}</li>
                <li>{"All files share the same position, scale and origin, so the colors line up on paper. Keep the paper still between pens."}</li>
                <li>{"The toolpath preview shows each path in the color of its pen. Below it, each file has its own preview, numbered in plotting order and framed like the whole drawing; click one to open it full size. Very light pens are shown on a dark background."}</li>
            </ul>
            <p><strong>{"Pen colors"}</strong></p>
            <ul>
                <li>{"Without pen colors, every distinct color gets its own file. Images traced into SVG often have dozens of similar shades."}</li>
                <li>{"With pen colors, each color goes to the pen it looks most similar to, so a traced image needs only a few pens. Enter the colors of the pens you have, such as "}<code>{"#000, #c0392b, #f39c12, #2e5cb8"}</code>{"."}</li>
                <li>{"Any CSS color works: "}<code>{"#f80"}</code>{", "}<code>{"#ff8800"}</code>{", "}<code>{"rgb(255, 136, 0)"}</code>{" or "}<code>{"orange"}</code>{"."}</li>
            </ul>
            <p><strong>{"Skip colors"}</strong></p>
            <ul>
                <li>{"Paths in these colors aren't drawn, with or without splitting. Use it for a white background or the paper color."}</li>
                <li>{"With pen colors, a color is skipped when it looks more similar to a skip color than to any pen. Very light colors may be skipped along with white, which is usually right, since they barely show on white paper. To keep one, add a pen close to it."}</li>
                <li>{"Without pen colors, only exact matches are skipped."}</li>
            </ul>
            <p>{"Edges shared by two colors are drawn once in each color, since each area is outlined separately."}</p>
        </Help>
    }
}
