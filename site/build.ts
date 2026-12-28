import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

process.chdir(join(import.meta.dir, '..'))
const out = 'target/site'
const api = '/api/rune_expressive/'
const project = 'https://github.com/shanthropic/rune-expressive'
const tagline = 'Material 3 Expressive components for Rune, written in Rust.'
const cargo = readFileSync('Cargo.toml', 'utf8').replaceAll('\r\n', '\n')
const { dependencies, package: pkg } = Bun.TOML.parse(cargo)
const { git, rev } = dependencies.rune
const manifest = `[package]
name = "hello-rune"
version = "0.1.0"
edition = "2024"

[dependencies]
rune-expressive = { git = "${project}" }
rune = { git = "${git}", rev = "${rev}" }`

const origin = process.env.SITE_ORIGIN ? new URL(process.env.SITE_ORIGIN).origin : ''
const basePath = (process.env.SITE_BASE_PATH || '').replace(/^\/+|\/+$/g, '')
if (basePath && !basePath.split('/').every(part => /^[\w-]+$/.test(part) && part !== '.' && part !== '..')) {
  throw Error('SITE_BASE_PATH must contain only slash-separated URL path segments.')
}
const base = basePath ? `/${basePath}` : ''
const publicURL = (path: string) => `${origin}${base}${path}`

// Keep source links root-relative; prefix generated HTML once at publication.
// Relative rustdoc and WebAssembly asset links continue to resolve unchanged.
function hostedHTML(html: string) {
  return html.replace(/\b(href|src|action)=(["'])\/(?!\/)/g, `$1=$2${base}/`)
}

const icon = (name: string) => `<svg class="icon icon-${name}" aria-hidden="true"><use href="/assets/icons.svg#${name}"></use></svg>`

// Static HTML cannot mount retained Rune controllers without WebGPU. Read their
// constructor defaults for stationary illustrations, never a second frame loop.
// Fail on a source change rather than silently publishing stale token values.
function librarySource(path: string) {
  return readFileSync(`src/${path}.rs`, 'utf8')
}

function sourceMatch(source: string, pattern: RegExp, label: string) {
  const match = source.match(pattern)
  if (!match) throw Error(`Missing ${label} for the static site adapter.`)
  return match
}

function defaultConfig(path: string) {
  const source = librarySource(path)
  const defaults = source.match(/impl Default for Config\s*\{\s*fn default\(\) -> Self\s*\{\s*Self\s*\{([\s\S]*?)\n\s*\}/)
  return defaults?.[1] ?? sourceMatch(source, /pub fn new\(\) -> Self\s*\{\s*Self\s*\{\s*config: Config\s*\{([\s\S]*?)\n\s*\}/, path)[1]
}

function defaultNumber(source: string, field: string) {
  return Number(sourceMatch(source, new RegExp(`\\b${field}:\\s*(?:f32\\s*=\\s*)?([0-9]+(?:\\.[0-9]+)?)(?=\\s*[,;])`), field)[1])
}

function defaultSize(source: string) {
  const match = sourceMatch(source, /\bsize:\s*\[([0-9.]+),\s*([0-9.]+)\]/, 'indicator size')
  return [Number(match[1]), Number(match[2])]
}

const palette = librarySource('color')
const expressive = sourceMatch(palette, /pub\s+fn\s+expressive_light\(\)\s*->\s*Self\s*\{([\s\S]*?)\.\.Self::light\(\)/, 'Expressive colors')[1]

function schemeColor(role: string) {
  const [, light, dark] = sourceMatch(palette, new RegExp(`\\b${role}:\\s*\\w+\\s*=\\s*\\(\\s*(\\w+),\\s*(\\w+)\\s*,?\\s*\\)`), role)
  const override = expressive.match(new RegExp(`\\b${role}:\\s*PaletteToken::(\\w+)\\s*\\.color\\(\\)`))?.[1]
  const hex = (token: string) => `#${sourceMatch(palette, new RegExp(`\\b${token}\\s*=\\s*0xFF([0-9A-Fa-f]{6})`), token)[1]}`
  return `light-dark(${hex(override || light)},${hex(dark)})`
}

function previewColors(prefix = 'indicator', fields = ['primary', 'primary_container', 'on_primary_container', 'secondary_container'], source?: string) {
  return fields.map(field => {
    const role = source ? sourceMatch(source, new RegExp(`\\b${field}:\\s*\\w+\\.(\\w+)\\s*,`), `${prefix} ${field}`)[1] : field
    return `--${prefix}-${field.replaceAll('_', '-')}:${schemeColor(role)}`
  }).join(';')
}

function typeStyle(field: string) {
  const pattern = new RegExp(`\\b${field}:\\s*\\w+\\s*=\\s*style\\(\\s*([\\d.]+),\\s*([\\d.]+),\\s*([\\d.]+),\\s*([\\d.-]+)`)
  const [, size, weight, line, tracking] = sourceMatch(librarySource('typography'), pattern, field)
  return { size: Number(size), weight: Number(weight), lineHeight: Number(line) / Number(size), tracking: Number(tracking) / Number(size) }
}

const layout = librarySource('layout')
const bodyLarge = typeStyle('body_large')
const radio = librarySource('components/radio_button')
const radioIcon = defaultNumber(radio, 'ICON_SIZE_DP')
const radioSize = radioIcon + 2 * defaultNumber(radio, 'PADDING_DP')
const toggle = librarySource('components/switch')

function controlStyles() {
  const divider = librarySource('components/divider')
  const thickness = defaultNumber(divider, 'THICKNESS_DP')
  const role = sourceMatch(divider, /color_scheme\.(\w+)/, 'divider color')[1]
  const target = defaultNumber(layout, 'MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP')
  const label = typeStyle('body_medium')
  return `\n:root {
  ${previewColors('radio', ['selected', 'unselected'], radio)};
  ${previewColors('switch', ['checked_track', 'checked_thumb', 'unchecked_track', 'unchecked_thumb', 'unchecked_border'], toggle)};
  --divider: ${thickness}px solid ${schemeColor(role)};
  --control-target: ${target}px;
}
.control-sample {
  background: ${schemeColor('surface_container_lowest')};
  color: ${schemeColor('on_surface')};
  font-size: ${label.size / bodyLarge.size}rem;
  font-weight: ${label.weight};
  line-height: ${label.lineHeight};
}\n`
}

function radioGlyph(selected: boolean) {
  const stroke = defaultNumber(radio, 'STROKE_WIDTH_DP')
  const dot = defaultNumber(radio, 'DOT_SIZE_DP')
  const center = `cx="${radioSize / 2}" cy="${radioSize / 2}"`
  const ring = `<circle ${center} r="${(radioIcon - stroke) / 2}" fill="none" stroke="currentColor" stroke-width="${stroke}"/>`
  const mark = selected ? `<circle ${center} r="${(dot - stroke) / 2}" fill="currentColor"/>` : ''
  return `<svg class="radio${selected ? ' selected' : ''}" width="${radioSize}" height="${radioSize}" viewBox="0 0 ${radioSize} ${radioSize}">${ring}${mark}</svg>`
}

// The theme button keeps native activation; its resting states match the preview.
function switchGlyph(checked: boolean) {
  const width = defaultNumber(toggle, 'TRACK_WIDTH_DP')
  const height = defaultNumber(toggle, 'TRACK_HEIGHT_DP')
  const outline = checked ? 0 : defaultNumber(toggle, 'TRACK_OUTLINE_WIDTH_DP')
  const thumb = defaultNumber(toggle, checked ? 'CHECKED_THUMB_DIAMETER_DP' : 'UNCHECKED_THUMB_DIAMETER_DP')
  const x = checked ? width - height / 2 : height / 2
  const y = height / 2
  const track = `<rect x="${outline / 2}" y="${outline / 2}" width="${width - outline}" height="${height - outline}" rx="${(height - outline) / 2}" stroke-width="${outline}"/>`
  return `<svg class="switch-${checked ? 'on' : 'off'}" aria-hidden="true" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${track}<circle cx="${x}" cy="${y}" r="${thumb / 2}"/></svg>`
}

const switchOff = switchGlyph(false)
const switchOn = switchGlyph(true)

function spaceDp(token: string) {
  return Number(sourceMatch(layout, new RegExp(`Self::${token}\\s*=>\\s*([0-9.]+)`), token)[1])
}

function dimension(source: string, field: string) {
  const token = source.match(new RegExp(`\\b${field}:\\s*f32\\s*=\\s*MeasurementToken::(Space\\d+)\\.dp\\(\\)`))
  return token ? spaceDp(token[1]) : defaultNumber(source, field)
}

// Scale each illustration's dimensions with its text size.
function geometry(defaults: string, size: number) {
  const shape = librarySource('shape')
  const em = (value: string | number) => `${Number(value) / size}em`
  const space = (token: string) => em(spaceDp(token))
  const spacing = (field: string) => em(dimension(defaults, field))
  const corner = (token: string) => em(sourceMatch(shape, new RegExp(`\\b${token}:\\s*Self\\s*=\\s*Self::Dp\\(\\s*([0-9.]+)\\s*\\)`), token)[1])
  return { em, space, spacing, corner }
}

function actionStyles() {
  const button = librarySource('components/button')
  const iconButton = librarySource('components/icon_button')
  const group = librarySource('components/button_group')
  const split = librarySource('components/split_button')
  const menu = librarySource('components/fab/menu')
  const trigger = librarySource('components/fab/toggle')
  const label = typeStyle('label_large')
  const { em, space, corner } = geometry(split, label.size)
  const small = (source: string, method: string) => sourceMatch(source,
    new RegExp(`fn ${method}\\([^}]*?::Small(?: \\| \\w+::Medium)? => ([^\\n]+)`), method)[1]
  const number = (source: string, method: string) => em(sourceMatch(small(source, method), /^([\d.]+),/, method)[1])
  const [, start, end] = sourceMatch(small(split, 'leading_padding_dp'), /\[(Space\d+)\.dp\(\), (Space\d+)/, 'leading padding')
  const gap = sourceMatch(small(button, 'icon_spacing_dp'), /MeasurementToken::(Space\d+)/, 'icon gap')[1]
  const inner = corner(sourceMatch(small(split, 'inner_corners'), /\[CornerSize::(\w+),/, 'split corner')[1])
  const item = geometry(menu, bodyLarge.size)
  const fab = librarySource('components/fab')
  const fabToken = (method: string, size: string) => sourceMatch(fab,
    new RegExp(`fn ${method}\\([^}]*?Self::${size}(?: \\| Self::MediumExtended)? => (?:crate::layout::MeasurementToken::)?([\\w.]+)`), method)[1]
  const fabSize = (method: string, size: string) => `${parseFloat(fabToken(method, size))}px`
  return `\n.icon-buttons {
  --icon-button-size: ${number(button, 'height_dp')};
  --icon-button-glyph: ${number(iconButton, 'icon_size_dp')};
  --icon-button-corner: ${corner('MEDIUM')};
}
.split-buttons, .toggle-buttons {
  gap: ${dimension(split, 'SPACING_DP')}px;
  --split-inner: ${inner};
  --split-leading: ${space(start)} ${space(end)};
  --split-trailing: ${number(split, 'trailing_padding_dp')};
  --split-icon: ${number(button, 'icon_size_dp')};
  --split-secondary-icon: ${number(split, 'trailing_icon_size_dp')};
  --split-height: ${number(button, 'height_dp')};
  --split-gap: ${space(gap)};
  --split-font: ${font('label_large')};
}
.button-groups {
  --group-gap: ${dimension(group, 'CONNECTED_SPACE_BETWEEN_DP')}px;
  --group-inner: ${corner('SMALL')};
  --group-height: ${number(button, 'height_dp')};
  --group-font: ${font('label_large')};
}
.floating-action-buttons, .extended-fabs {
  ${previewColors('fab', ['container', 'content'], fab)};
  --fab-height: ${fabSize('height_dp', 'Medium')};
  --fab-icon: ${fabSize('icon_size_dp', 'Medium')};
  --fab-radius: ${item.corner('LARGE_INCREASED').replace('em', 'rem')};
}
.extended-fabs {
  --fab-height: ${fabSize('height_dp', 'SmallExtended')};
  --fab-icon: ${fabSize('icon_size_dp', 'SmallExtended')};
  --fab-radius: ${item.corner('LARGE').replace('em', 'rem')};
  --fab-inset: ${item.space(fabToken('horizontal_padding_dp', 'SmallExtended').split('.')[0])};
  --fab-gap: ${item.space(fabToken('icon_label_space_dp', 'SmallExtended').split('.')[0])};
  --fab-font: ${font('title_medium')};
}
.fab-menu {
  ${previewColors('fab', ['primary_container', 'on_primary_container', 'primary', 'on_primary'])};
  --fab-item-height: ${item.spacing('ITEM_MIN_HEIGHT_DP')};
  --fab-padding: ${item.spacing('ITEM_PADDING_HORIZONTAL_DP')};
  --fab-icon: ${item.spacing('ITEM_ICON_SIZE_DP')};
  --fab-item-gap: ${item.spacing('ITEM_SPACING_VERTICAL_DP')};
  --fab-gap: ${item.spacing('MENU_BUTTON_GAP_DP')};
  --fab-size: ${item.em(defaultNumber(trigger, 'FINAL_SIZE_DP'))};
  --fab-close: ${item.em(defaultNumber(trigger, 'FINAL_ICON_SIZE_DP'))};
}\n`
}

function listStyles() {
  const defaults = librarySource('components/list_item/defaults')
  const { em, space, spacing, corner } = geometry(defaults, bodyLarge.size)
  const padding = sourceMatch(defaults, /CONTENT_PADDING_DP:[^=]+=\s*\[([^\]]+)\]/, 'list padding')[1]
  const insets = Array.from(padding.matchAll(/MeasurementToken::(Space\d+)/g), ([, token]) => space(token))
  if (insets.length !== 4) throw Error('Expected four list padding tokens.')
  const [start, top, end, bottom] = insets
  const colors = previewColors('list', ['surface', 'on_surface', 'secondary_container', 'on_secondary_container'])
  return `\n.segments {
  ${colors};
  font-weight: ${bodyLarge.weight};
  line-height: ${bodyLarge.lineHeight};
  --list-gap: ${spacing('SEGMENTED_GAP_DP')};
  --list-inline: ${start} ${end};
  --list-block: ${top} ${bottom};
  --list-spacing: ${spacing('INTERNAL_SPACING_DP')};
  --list-height: ${em(defaultNumber(defaults, 'ONE_LINE_MIN_HEIGHT_DP'))};
  --list-radio: ${em(radioSize)};
  --list-inner: ${corner('EXTRA_SMALL')};
  --list-hover: ${corner('MEDIUM')};
  --list-outer: ${corner('LARGE')};
}\n`
}

function listPreview() {
  const rows = ['Leisurely', 'Steady', 'Brisk'].map((pace, i) => {
    return `<div${i === 0 ? ' class="selected"' : ''}>${radioGlyph(i === 0)}${pace}</div>`
  })
  return `<div class="segments">${rows.join('')}</div>`
}

function menuStyles() {
  const defaults = librarySource('components/menu/defaults')
  const label = typeStyle('label_large')
  const { em, spacing, corner } = geometry(defaults, label.size)
  const level = sourceMatch(defaults, /SHADOW_ELEVATION_DP:\s*f32\s*=\s*Elevation::(Level\d+)/, 'menu elevation')[1]
  const elevation = sourceMatch(librarySource('elevation'), new RegExp(`Self::${level}\\s*=>\\s*([0-9.]+)`), level)[1]
  return `\n.vertical-menu {
  ${previewColors('menu', ['surface_container_low', 'tertiary_container', 'on_tertiary_container', 'tertiary', 'on_tertiary'])};
  ${previewColors('menu', ['text', 'leading_icon'], defaults)};
  font-size: ${label.size / bodyLarge.size}rem;
  font-weight: ${label.weight};
  line-height: ${label.lineHeight};
  --menu-gap: ${spacing('GROUP_SPACING_DP')};
  --menu-padding: ${spacing('GROUP_VERTICAL_PADDING_DP')} ${spacing('ITEM_OUTER_HORIZONTAL_PADDING_DP')};
  --menu-item-padding: ${spacing('ITEM_VERTICAL_PADDING_DP')} ${spacing('ITEM_HORIZONTAL_PADDING_DP')};
  --menu-item-min: ${em(defaultNumber(defaults, 'ITEM_MIN_WIDTH_DP'))};
  --menu-item-max: ${em(defaultNumber(defaults, 'ITEM_MAX_WIDTH_DP'))};
  --menu-height: ${em(defaultNumber(defaults, 'ITEM_MIN_HEIGHT_DP'))};
  --menu-icon: ${spacing('LEADING_ICON_SIZE_DP')};
  --menu-spacing: ${spacing('LEADING_SPACING_DP')};
  --menu-group-inner: ${corner('SMALL')};
  --menu-group-outer: ${corner('LARGE')};
  --menu-item-inner: ${corner('EXTRA_SMALL')};
  --menu-item-outer: ${corner('MEDIUM')};
  --menu-elevation: ${em(elevation)};
}\n`
}

function menuPreview() {
  return `<div class="vertical-menu">
    <div class="menu-group"><div>${icon('reverse')}Reverse route</div></div>
    <div class="menu-group vibrant"><div class="selected">${icon('check')}Kilometers</div><div class="unselected">Miles</div></div>
  </div>`
}

// Browser destinations are real links, so they work before scripts load and
// can open in other tabs. Use the same top-icon defaults for links and artwork.
function navigationStyles() {
  const navigation = librarySource('components/navigation/mod')
  const bar = librarySource('components/navigation/bar')
  const rail = librarySource('components/navigation/rail')
  const label = typeStyle('label_medium')
  const em = (dp: number) => `${dp / label.size}em`
  const rem = (dp: number) => `${dp / bodyLarge.size}rem`
  const colors = previewColors('nav', ['selected_icon', 'selected_text_top', 'selected_indicator', 'unselected_icon', 'unselected_text'], navigation)
  const barSurface = sourceMatch(bar, /color_scheme\.(\w+)/, 'bar container')[1]
  const railSurface = sourceMatch(rail, /\bcontainer:\s*scheme\.(\w+)/, 'rail container')[1]
  const railPadding = sourceMatch(rail, /CONTENT_PADDING:\s*NavigationPadding\s*=\s*NavigationPadding\s*\{([^}]+)\}/, 'rail padding')[1]
  const hover = sourceMatch(librarySource('interaction'), /Self::Hovered\s*=>\s*([\d.]+)/, 'hover opacity')[1]
  function itemStyles(type: string, gap: string) {
    const defaults = sourceMatch(navigation, new RegExp(`impl ${type}ItemDefaults\\s*\\{([\\s\\S]*?)\\n\\}`), type)[1]
    return `--nav-icon: ${em(dimension(defaults, 'ICON_SIZE_DP'))};
  --nav-indicator-width: ${em(dimension(defaults, 'INDICATOR_WIDTH_DP'))};
  --nav-indicator-height: ${em(dimension(defaults, 'INDICATOR_HEIGHT_DP'))};
  --nav-label-gap: ${em(dimension(defaults, gap))};`
  }
  return `\n:root {
  --rail-width: ${rem(dimension(rail, 'COLLAPSED_WIDTH_DP'))};
  --bar-height: ${rem(dimension(bar, 'CONTAINER_HEIGHT_DP'))};
  --rail-surface: ${schemeColor(railSurface)};
  --rail-padding-top: ${rem(defaultNumber(railPadding, 'top'))};
  --rail-header-space: ${rem(dimension(rail, 'HEADER_SPACE_DP'))};
}
.destinations {
  ${colors};
  --nav-hover: ${Number(hover) * 100}%;
  font-size: ${rem(label.size)};
  font-weight: ${label.weight};
  line-height: ${label.lineHeight};
  letter-spacing: ${label.tracking}em;
}
.bar {
  ${itemStyles('ShortNavigationBar', 'ICON_LABEL_SPACE_DP')}
  --nav-height: var(--bar-height);
  background: ${schemeColor(barSurface)};
}
.rail {
  ${itemStyles('WideNavigationRail', 'TOP_ICON_LABEL_SPACE_DP')}
  --nav-height: ${em(dimension(rail, 'COLLAPSED_ITEM_MIN_HEIGHT_DP'))};
  gap: ${em(dimension(rail, 'ITEM_VERTICAL_SPACE_DP'))};
  background: var(--rail-surface);
}\n`
}

function destination(name: string, label: string) {
  const glyph = name === 'home' ? '<img src="/assets/mark.svg" alt="">' : icon(name)
  return `<span>${glyph}</span>${label}`
}

function navigationPreview(kind: 'bar' | 'rail') {
  const items = [['trails', 'Trails'], ['camp', 'Camps'], ['heart', 'Saved']].map(([name, label], i) =>
    `<div${i === 0 ? ' class="selected"' : ''}>${destination(name, label)}</div>`)
  return `<div class="destinations ${kind}">${items.join('')}</div>`
}

function font(role: string) {
  const { size, weight, lineHeight } = typeStyle(role)
  return `${weight} ${size / bodyLarge.size}rem/${lineHeight} var(--font-family)`
}

// Native links and buttons retain browser navigation and focus. Share the
// resting top bar's geometry and palette with the narrow site header.
function appBarStyles() {
  const top = librarySource('components/app_bar/top')
  const bottom = librarySource('components/app_bar/bottom')
  const { spacing } = geometry(bottom, bodyLarge.size)
  const height = defaultNumber(top, 'EXPANDED_HEIGHT_DP')
  const padding = sourceMatch(librarySource('components/app_bar/top/layout'), /let side = dp\(([\d.]+)\)/, 'top bar padding')[1]
  const iconSize = sourceMatch(librarySource('components/icon_button'), /ButtonSize::Small \| ButtonSize::Medium => ([\d.]+)/, 'small icon')[1]
  const container = sourceMatch(bottom, /color_scheme\.(\w+)/, 'bottom bar container')[1]
  return `\n:root {
  ${previewColors('top-bar', ['container', 'navigation_icon', 'title', 'subtitle', 'action_icon'], top)};
  --top-bar-height: max(${height}px, ${height / bodyLarge.size}rem);
  --top-bar-padding: ${padding}px;
  --app-bar-icon: ${iconSize}px;
  --app-bar-title-font: ${font('title_large')};
  --app-bar-subtitle-font: ${font('label_medium')};
}
.bottom-bar {
  --bottom-bar-height: ${defaultNumber(bottom, 'FLEXIBLE_HEIGHT_DP')}px;
  --bottom-bar-padding: ${spacing('FLEXIBLE_HORIZONTAL_PADDING_DP')};
  --bottom-bar-container: ${schemeColor(container)};
  --bottom-bar-content: ${schemeColor('on_surface')};
}\n`
}

function appBarPreview() {
  return `<div class="bar-sample">
    <div class="top-bar">${icon('trails')}<div>Fox ridge<small>4 km · 1 hour</small></div>${icon('heart')}</div>
    <div class="bottom-bar">${icon('search')}${icon('foundations')}${icon('start')}</div>
  </div>`
}

function sheetStyles() {
  const sheet = librarySource('components/bottom_sheet/mod')
  const { corner } = geometry(sheet, bodyLarge.size)
  const container = sourceMatch(sheet, /color_scheme\.(\w+)/, 'sheet container')[1]
  return `\n.sheet-sample {
  --sheet-container: ${schemeColor(container)};
  --sheet-content: ${schemeColor('on_surface')};
  --sheet-handle: ${schemeColor('on_surface_variant')};
  --sheet-corner: ${corner('EXTRA_LARGE')};
  --sheet-handle-padding: ${defaultNumber(sheet, 'DRAG_HANDLE_VERTICAL_PADDING_DP')}px;
  --sheet-handle-width: ${defaultNumber(sheet, 'DRAG_HANDLE_WIDTH_DP')}px;
  --sheet-handle-height: ${defaultNumber(sheet, 'DRAG_HANDLE_HEIGHT_DP')}px;
  --sheet-body-font: ${font('body_large')};
}\n`
}

function sheetPreview() {
  return `<div class="sheet-sample"><div>Fox ridge</div>4 km · 1 hour</div>`
}

function loadingPreview(containedOnly = false) {
  const source = librarySource('components/loading_indicator')
  const width = defaultNumber(source, 'CONTAINER_WIDTH_DP')
  const height = defaultNumber(source, 'CONTAINER_HEIGHT_DP')
  const active = defaultNumber(source, 'INDICATOR_SIZE_DP')
  // Original decorative glyph; it is not a sampled frame of the morph sequence.
  const glyph = `<g transform="translate(${width / 2} ${height / 2}) scale(${active / 40})"><path d="M0-20C5-20 5-11 10-10S20-6 20 0 11 5 10 10 6 20 0 20-5 11-10 10-20 6-20 0-11-5-10-10-6-20 0-20Z"/></g>`
  const plain = `<svg width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${glyph}</svg>`
  return `<div class="indicator-pair" style="${previewColors()}">${containedOnly ? '' : plain}<svg class="indicator-contained" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><rect width="${width}" height="${height}" rx="${Math.min(width, height) / 2}"/>${glyph}</svg></div>`
}

// Keep native HTML input, focus restoration and links available independently
// of the Rune canvas. Use the same docked gap and contained layout as the demo.
function inputStyles() {
  const search = librarySource('components/search')
  const field = librarySource('components/text_field/defaults')
  const chip = librarySource('components/chip/defaults')
  const wheel = librarySource('components/scroll_field')
  const time = librarySource('components/time_picker')
  const { corner, space } = geometry(field, bodyLarge.size)
  const size = (src: string, key: string) => `${dimension(src, key) / bodyLarge.size}rem`
  return `\n:root {
  ${previewColors('search', ['container', 'full_screen_container', 'text', 'placeholder'], search)};
  --search-height: ${size(search, 'INPUT_FIELD_HEIGHT_DP')};
  --search-width: ${size(search, 'MAX_WIDTH_DP')};
  --search-inset: ${size(search, 'HORIZONTAL_PADDING_DP')};
  --search-gap: ${size(search, 'DOCKED_DROPDOWN_GAP_DP')};
  --search-radius: ${size(search, 'DOCKED_DROPDOWN_RADIUS_DP')};
  --search-results: ${100 * defaultNumber(search, 'DOCKED_MAX_HEIGHT_FRACTION')}dvh;
  --search-scrim: color-mix(in srgb, ${schemeColor('scrim')} ${100 * defaultNumber(search, 'DOCKED_SCRIM_OPACITY')}%, transparent);
  --search-screen-gap: ${size(search, 'FULL_SCREEN_RESULTS_GAP_DP')};
  --search-screen-inset: ${size(search, 'FULL_SCREEN_TOP_PADDING_DP')} ${size(search, 'FULL_SCREEN_HORIZONTAL_PADDING_DP')};
  --input-font: ${font('body_large')};
}
.preview {
  ${previewColors('sample', ['primary', 'on_primary', 'secondary_container', 'on_secondary_container', 'on_surface', 'on_surface_variant', 'surface_container', 'outline_variant'])};
  --sample-label: ${font('label_large')};
  --sample-inset: ${space('Space200').replace('em', 'rem')};
  --sample-corner: ${corner('MEDIUM').replace('em', 'rem')};
  --toolbar-height: ${size(librarySource('components/floating_toolbar'), 'CONTAINER_SIZE_DP')};
}
.text-fields {
  ${previewColors('field', ['input', 'container'], field)};
  --field-gap: ${size(field, 'CONNECTED_GAP_DP')};
  --field-height: ${size(field, 'MIN_HEIGHT_DP')};
  --field-inner: ${size(field, 'CONNECTED_INNER_CORNER_DP')};
  --field-outer: ${size(field, 'CONNECTED_OUTER_CORNER_DP')};
  --field-label: ${font('body_small')};
  --field-padding: ${size(field, 'PADDING_DP')};
}
.chips {
  --chip-height: ${size(chip, 'HEIGHT_DP')};
  --chip-inset: ${size(chip, 'HORIZONTAL_SPACING_DP')};
  --chip-gap: ${size(chip, 'COMPACT_HORIZONTAL_SPACING_DP')};
  --chip-icon: ${size(chip, 'ICON_SIZE_DP')};
}
.scroll-field {
  ${previewColors('wheel', ['container', 'content', 'selected_content'], wheel)};
  --wheel-height: ${size(wheel, 'SCROLL_FIELD_HEIGHT_DP')};
  --wheel-step: ${size(wheel, 'ITEM_HEIGHT_DP')};
  --wheel-type: ${font('display_medium')};
  --wheel-selected: ${font('display_large_emphasized')};
  --wheel-corner: ${corner('LARGE').replace('em', 'rem')};
}
.time-pickers {
  ${previewColors('time', ['field_container', 'selected_content', 'field_content', 'focused_border'], time)};
  --time-height: ${size(time, 'FIELD_HEIGHT_DP')};
  --time-width: ${size(time, 'FIELD_WIDTH_DP')};
  --time-separator: ${size(time, 'SEPARATOR_WIDTH_DP')};
  --time-corner: ${corner('LARGE').replace('em', 'rem')};
  --time-font: ${font('display_large')};
}\n`
}

function wavyPreview() {
  const linear = defaultConfig('components/wavy_progress/linear')
  const circular = defaultConfig('components/wavy_progress/circular')
  const stroke = defaultNumber(librarySource('components/wavy_progress'), 'width')
  const [width, height] = defaultSize(linear)
  const wavelength = defaultNumber(linear, 'wavelength')
  const gap = defaultNumber(linear, 'gap')
  const stop = defaultNumber(linear, 'stop')
  const end = width * .62
  const line = Array.from({ length: 73 }, (_, index) => {
    const x = stroke / 2 + (end - stroke / 2) * index / 72
    const y = height / 2 + Math.sin(x / wavelength * Math.PI * 2) * (height - stroke) / 2
    return `${index ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`
  }).join(' ')
  const size = defaultNumber(circular, 'size')
  const ringWavelength = defaultNumber(circular, 'wavelength')
  const ringGap = defaultNumber(circular, 'gap')
  const radius = size / 2 - stroke
  const waves = Math.max(1, Math.round(Math.PI * 2 * radius / ringWavelength))
  const trackLength = Math.max(0, Math.PI * 2 * radius * .38 - 2 * (ringGap + stroke))
  const trackStart = 360 * .62 - 90 + (ringGap + stroke) / radius * 180 / Math.PI
  const ring = Array.from({ length: 97 }, (_, index) => {
    const angle = -Math.PI / 2 + Math.PI * 2 * .62 * index / 96
    const r = radius + Math.sin((angle + Math.PI / 2) * waves) * stroke / 2
    return `${index ? 'L' : 'M'}${(size / 2 + Math.cos(angle) * r).toFixed(2)} ${(size / 2 + Math.sin(angle) * r).toFixed(2)}`
  }).join(' ')
  return `<div class="indicator-stack" style="${previewColors()}"><svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" fill="none" stroke-width="${stroke}" stroke-linecap="round"><circle class="indicator-track" cx="${size / 2}" cy="${size / 2}" r="${radius}" stroke-dasharray="${trackLength} ${Math.PI * 2 * radius}" transform="rotate(${trackStart} ${size / 2} ${size / 2})"/><path class="indicator-active" d="${ring}"/></svg><svg class="indicator-linear" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" fill="none" stroke-width="${stroke}" stroke-linecap="round"><path class="indicator-track" d="M${end + gap + stroke} ${height / 2}H${width - stroke / 2}"/><path class="indicator-active" d="${line}"/><circle class="indicator-stop" cx="${width - stop / 2}" cy="${height / 2}" r="${stop / 2}" stroke="none"/></svg></div>`
}

function stackedBarsPreview() {
  const { corner, space, em } = geometry('', bodyLarge.size)
  const style = [previewColors('plot', ['surface_container_low', 'secondary']),
    `--plot-gap:${space('Space75')}`, `--segment-gap:${space('Space25')}`,
    `--segment-radius:${corner('EXTRA_SMALL')}`, `--plot-below:${space('Space300')}`,
    `--plot-radius:${corner('LARGE_INCREASED')}`].join(';')
  // Decorative segment heights in dp. Inspection and scaling belong to the Rune view.
  const columns = [[32, 16, 8], [48, 20, 12], [40, 12, 6], [56, 24, 16],
    [44, 24, 8], [64, 32, 20], [48, 28, 12], [60, 16, 8], [72, 24, 24], [56, 12, 16]]
  return `<div style="${style}">${columns.map(([base, top, below]) =>
    `<div><i style="height:${em(top)}"></i><i style="height:${em(base)}"></i><i style="height:${em(below)}"></i></div>`
  ).join('')}</div>`
}

type Preview = [key: string, symbol: string, module: string, preview: string]
const materialPreviews: Preview[] = [
  ['buttons', 'Button', 'button', '<span>Save</span>'],
  ['icon-buttons', 'IconButton', 'icon_button', `<span>${icon('heart')}</span>`],
  ['split-buttons', 'SplitButtonLayout', 'split_button', `<span>${icon('play')} Play</span><span>${icon('shuffle')}</span>`],
  ['button-groups', 'ButtonGroup', 'button_group', `<span>Day</span><span>${icon('check')}Week</span><span>Month</span>`],
  ['toggle-buttons', 'ToggleButton', 'toggle_button', `<span>${icon('check')}Saved</span>`],
  ['chips', 'FilterChip', 'chip', `<span>${icon('check')}Nearby</span><span>Open</span>`],
  ['floating-action-buttons', 'MediumFloatingActionButton', 'fab', `<span>${icon('heart')}</span>`],
  ['extended-fabs', 'SmallExtendedFloatingActionButton', 'fab', `<span>${icon('play')}Play mix</span>`],
  ['fab-menu', 'FloatingActionButtonMenu', 'fab', `<span>${icon('heart')}</span><span>${icon('shuffle')}</span><span>${icon('close')}</span>`],
  ['floating-toolbars', 'HorizontalFloatingToolbar', 'floating_toolbar', `<div>${icon('trails')}${icon('camp')}${icon('heart')}</div>`],
  ['loading-indicators', 'LoadingIndicator', 'loading_indicator', loadingPreview()],
  ['pull-to-refresh', 'PullToRefreshBox', 'pull_to_refresh', `${loadingPreview(true)}<div class="segments"><div>${icon('trails')}New trails</div></div>`],
  ['wavy-progress', 'LinearWavyProgressIndicator', 'wavy_progress', wavyPreview()],
  ['navigation-bar', 'ShortNavigationBar', 'navigation', navigationPreview('bar')],
  ['navigation-rail', 'WideNavigationRail', 'navigation', navigationPreview('rail')],
  ['app-bars', 'TopAppBar', 'app_bar', appBarPreview()],
  ['bottom-sheets', 'BottomSheet', 'bottom_sheet', sheetPreview()],
  ['lists', 'SegmentedListItem', 'list_item', listPreview()],
  ['menus', 'DropdownMenuPopup', 'menu', menuPreview()],
  ['text-fields', 'TextField', 'text_field', '<div><small>From</small>Pine loop</div><div><small>To</small>Fox ridge</div>'],
  ['search', 'SearchBar', 'search', `<div>${icon('search')}Search trails</div>`],
  ['scroll-field', 'ScrollField', 'scroll_field', '<div>14<strong>15</strong>16</div>'],
  ['time-pickers', 'TimePicker', 'time_picker', '<div>09</div><b>:</b><div>30</div>'],
  ['radio-buttons', 'RadioButton', 'radio_button', `<div class="control-sample"><div>${radioGlyph(true)}Terrain</div><div>${radioGlyph(false)}Street</div></div>`],
  ['dividers', 'HorizontalDivider', 'divider', '<div class="control-sample"><div>Map summary</div><div>Map style<br>Terrain</div><div>Layers visible<br>2 of 4</div></div>'],
  ['switches', 'Switch', 'switch', `<div class="control-sample"><div>Trails${switchOn}</div><div>Bike routes${switchOff}</div></div>`],
]
const extendedPreviews: Preview[] = [
  ['stacked-bars', 'StackedBars', 'stacked_bars', stackedBarsPreview()],
]
const sections = [
  ['/', 'Home', 'home'], ['/get-started/', 'Get started', 'start'],
  ['/components/', 'Components', 'components'], ['/foundations/', 'Foundations', 'foundations'],
]
const tools = [
  [api, 'API', 'api'], ['/playground/', 'Playground', 'play'],
]

function guide(slug: string, symbol: string, doc: string) {
  const url = `/${slug}/`
  const raw = `/${slug}.md`
  const markdown = readFileSync(`site/content${raw}`, 'utf8').replaceAll('\r\n', '\n')
    .replace('{{manifest}}', manifest).replace('{{revision}}', rev.slice(0, 7)).trim()
  const [heading, summary, ...body] = markdown.split('\n\n')
  const title = heading.slice(2)
  const anchors = markdown.split(/^## /m).slice(1).map(section => {
    const [label, ...text] = section.split('\n')
    return { label, id: label.toLowerCase().replace(/[^a-z0-9]+/g, '-'), terms: text.join(' ').trim() }
  })
  const reference = `${api}${doc}`
  if (!existsSync(`target/doc/rune_expressive/${doc}`)) throw Error(`Missing rustdoc for ${symbol}. Run cargo doc --lib --no-deps --features extended.`)
  const source = `${markdown}\n\n[${symbol} API](${reference}) · [Playground](/playground/)\n`
  return { url, raw, title, summary, body: body.join('\n\n'), anchors, reference, source, symbol }
}

const start = guide('get-started', 'rune_expressive', 'index.html')
const foundations = guide('foundations', 'MaterialExpressiveTheme', 'theme/struct.MaterialExpressiveTheme.html')
type Guide = ReturnType<typeof guide>
type Component = Guide & { key: string, preview: string }
function componentGuides(namespace: 'components' | 'extended', entries: Preview[]): Component[] {
  return entries.map(([key, symbol, module, preview]) => {
    const path = `${namespace}/${module}`
    const kind = existsSync(`target/doc/rune_expressive/${path}/type.${symbol}.html`) ? 'type' : 'struct'
    return { ...guide(`${namespace}/${key}`, symbol, `${path}/${kind}.${symbol}.html`), key, preview }
  })
}
const material = componentGuides('components', materialPreviews)
const extended = componentGuides('extended', extendedPreviews)
const guides = [start, ...material, ...extended, foundations]
const escape = Bun.escapeHTML
const search = [
  ...guides.map(g => ({ label: g.title, url: g.url, terms: g.symbol })),
  ...guides.flatMap(g => g.anchors.map(({ label, id, terms }) => ({
    label: `${g.title} / ${label}`, url: `${g.url}#${id}`, terms,
  }))),
  { label: 'Playground', url: '/playground/', terms: 'demo' },
  { label: 'Rust API', url: api, terms: 'rustdoc' },
]

function write(path: string, text: string) {
  const file = join(out, path)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, path.endsWith('.html') ? hostedHTML(text) : text)
}

function page(url: string, title: string, description: string, main: string, raw?: string) {
  function link([href, label, name]: string[]) {
    const active = url === href || (href === '/components/' && (url.startsWith(href) || url.startsWith('/extended/')))
    return `<a href="${href}"${active ? ` aria-current="${href === url ? 'page' : 'true'}"` : ''}>${destination(name, label)}</a>`
  }
  const links = sections.map(link).join('')
  const shortcuts = tools.map(([href, label, name]) => `<a href="${href}" aria-label="${label}" title="${label}">${icon(name)}</a>`).join('')
  write(`${url}index.html`, `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${escape(title)} · Rune Expressive</title>
  <meta name="description" content="${escape(description)}">
  ${origin ? `<link rel="canonical" href="${publicURL(url)}">` : ''}
  ${raw ? `<link rel="alternate" type="text/markdown" href="${raw}">` : ''}
  <link rel="icon" href="/assets/mark.svg" type="image/svg+xml">
  <link rel="stylesheet" href="/assets/site.css?v=${styleVersion}">
  <script>try{document.documentElement.dataset.theme=localStorage.getItem('theme')||''}catch{}</script>
  <script src="/assets/site.js?v=${scriptVersion}" defer></script>
</head>
<body>
  <a class="skip" href="#content">Skip to content</a>
  <header>
    <a class="brand" href="/" aria-label="Rune Expressive home"><img src="/assets/mark.svg" width="30" height="30" alt=""><span>Rune Expressive</span></a>
    <div class="shortcuts">${shortcuts}</div>
    <button id="search" aria-label="Search docs" aria-haspopup="dialog" title="Search docs (/)" hidden>${icon('search')}</button>
    <nav class="destinations rail" aria-label="Main">${links}${tools.map(link).join('')}</nav>
    <button class="theme" role="switch" aria-checked="false" aria-label="Dark theme" title="Toggle theme" hidden>${icon('moon')}${switchOff}${switchOn}<span>Dark theme</span></button>
  </header>
  <nav class="destinations bar" aria-label="Main">${links}</nav>
  <main id="content" tabindex="-1">${main}</main>
  <footer>
    <span>Rune Expressive <small>v${pkg.version}</small></span>
    <a href="/llms.txt">llms.txt</a><a href="${project}">GitHub</a>
  </footer>
  <dialog aria-label="Search docs">
    <form method="dialog">${icon('search')}<input aria-label="Search docs" placeholder="Search docs" type="search" autofocus autocomplete="off"><button type="button" aria-label="Close search">${icon('close')}</button></form>
    <nav class="segments" aria-label="Search results"></nav><p role="status" hidden>No matches</p>
  </dialog>
</body>
</html>\n`)
}

function artwork(g: Component) {
  return `<div class="preview ${g.key}" aria-hidden="true">${g.preview}</div>`
}

function tiles(components: Component[], descriptions = false) {
  return `<div class="tiles">${components.map(g => `<a href="${g.url}">${artwork(g)}
    <div><strong>${g.title}${icon('next')}</strong>${descriptions ? `<p>${g.summary}</p>` : ''}</div>
  </a>`).join('')}</div>`
}

function catalog(descriptions = false) {
  const heading = descriptions ? 'h2' : 'h3'
  return `<section><${heading}>Material components</${heading}>${tiles(material, descriptions)}</section>
    <section><${heading}>Extended components</${heading}>${tiles(extended, descriptions)}</section>`
}

function article(g: Guide | Component) {
  const anchors = g.anchors.map(({ label, id }) => `<a href="#${id}">${label}</a>`).join('')
  const body = Bun.markdown.html(g.body, { tables: true })
    .replace(/<h2>(.*?)<\/h2>/g, (_, label) => {
      const { id } = g.anchors.find(a => a.label === label)!
      return `<h2 id="${id}" tabindex="-1"><a href="#${id}">${label}</a></h2>`
    })
    .replace(/<pre><code class="language-(\w+)">([\s\S]*?)<\/code><\/pre>/g, (_, lang, code) => `
      <div class="snippet"><div><span>${lang === 'sh' ? 'Shell' : lang === 'toml' ? 'Cargo.toml' : 'Rust'}</span>
      <button class="copy" hidden>${icon('copy')}<span aria-live="polite">Copy</span></button></div>
      <pre><code>${code.trimEnd()}</code></pre></div>`)
  const component = 'preview' in g
  return `<div class="guide">
    <div class="intro">
      <div>${component ? '<a href="/components/">Components</a>' : ''}
        <h1>${g.title}</h1><p>${g.summary}</p>
        <div class="actions">
          ${component ? `<a class="pill" href="/playground/">${icon('play')}Playground</a>` : ''}
          <a href="${g.reference}">${icon('api')}API</a><a type="text/markdown" href="${g.raw}">${icon('file')}Markdown</a>
        </div>
      </div>${component ? `<a class="launch" href="/playground/">${artwork(g)}<span>${icon('play')}Playground</span></a>` : ''}
    </div>
    <div class="reading">
      <aside><strong>On this page</strong><nav aria-label="On this page">${anchors}</nav></aside>
      <article>${body}</article>
    </div>
  </div>`
}

if (!existsSync('demo/web/app_bg.wasm')) throw Error('Run bash demo/build-web.sh first.')
const styles = controlStyles() + actionStyles() + listStyles() + menuStyles() + navigationStyles() + appBarStyles() + sheetStyles() + inputStyles()
rmSync(out, { recursive: true, force: true })
cpSync('site/assets', `${out}/assets`, { recursive: true })
appendFileSync(`${out}/assets/site.css`, styles)
// Keep cached theme controls in sync with the generated markup and palette.
const styleVersion = Bun.hash(readFileSync(`${out}/assets/site.css`)).toString(36)
const scriptVersion = Bun.hash(readFileSync(`${out}/assets/site.js`)).toString(36)
cpSync('target/doc', `${out}/api`, { recursive: true, filter: path => !path.endsWith('.lock') })
for (const file of [
  'app.js', 'app_bg.wasm', 'snippets', 'Inter-Regular.ttf', 'Inter-Medium.ttf', 'Inter-SemiBold.ttf',
  'LICENSE', 'NOTICE', 'Inter-LICENSE.txt',
]) {
  cpSync(`demo/web/${file}`, `${out}/playground/${file}`, { recursive: true })
}
write('playground/index.html', readFileSync('demo/web/index.html', 'utf8')
  .replace('<p>Rune &nbsp;/&nbsp; Material 3 Expressive</p>', '<p><a href="/components/" style="color:inherit">← Components</a></p>'))

page('/', 'Home', tagline, `
  <section class="hero">
    <div>
      <h1>Rune <span>Expressive</span></h1>
      <p>${tagline}</p>
      <div class="actions">
        <a class="pill" href="/get-started/">Get started ${icon('next')}</a>
        <a class="pill outline" href="/playground/">${icon('play')} Playground</a>
      </div>
    </div>
    <img src="/assets/expressive.svg" alt="" width="660" height="500">
  </section>
  <section class="collection"><h2><a href="/components/">Components ${icon('next')}</a></h2>${catalog()}</section>
  <section class="collection"><h2><a href="/foundations/">Foundations ${icon('next')}</a></h2>
    <div class="topics">${foundations.anchors.map(({ label, id }, i) => `<a href="/foundations/#${id}">${icon(['foundations','palette','type','components','motion','shuffle'][i])}${label}</a>`).join('')}</div>
  </section>`)

page('/components/', 'Components', 'Browse Rune Expressive components and Rust examples.',
  `<section class="catalog"><h1>Components</h1>${catalog(true)}</section>`)
for (const g of guides) {
  page(g.url, g.title, g.summary, article(g), g.raw)
  write(g.raw, g.source.replaceAll('](/', `](${origin}${base}/`))
}
write('llms.txt', `# Rune Expressive\n\n> ${tagline} Crate ${pkg.version}, Rune ${rev}.\n\n${guides.map(g => `- [${g.title}](${publicURL(g.raw)}) ${g.summary}`).join('\n')}\n- [Rust API](${publicURL(api)})\n`)
write('search.json', JSON.stringify(search.map(item => ({ ...item, url: `${base}${item.url}` }))))
write('.nojekyll', '')
