import { icon } from './icons'
import { librarySource, schemeColor, sourceMatch } from './tokens'

function defaultConfig(path: string) {
  const source = librarySource(path)
  const defaults = source.match(/impl Default for Config\s*\{\s*fn default\(\) -> Self\s*\{\s*Self\s*\{([\s\S]*?)\n\s*\}/)
  return defaults?.[1] ?? sourceMatch(source, /pub fn new\(\) -> Self\s*\{\s*Self\s*\{\s*config: Config\s*\{([\s\S]*?)\n\s*\}/, path)[1]
}

function defaultNumber(source: string, field: string) {
  return Number(sourceMatch(source, new RegExp(`\\b${field}:\\s*(?:f32\\s*=\\s*)?([0-9]+(?:\\.[0-9]*)?)(?=\\s*[,;])`), field)[1])
}

function defaultSize(source: string) {
  const match = sourceMatch(source, /\bsize:\s*\[([0-9.]+),\s*([0-9.]+)\]/, 'indicator size')
  return [Number(match[1]), Number(match[2])]
}

function previewColors(prefix: string, fields: string[], source?: string) {
  return fields.map(field => {
    const role = source ? sourceMatch(source, new RegExp(`\\b${field}:\\s*\\w+\\.(\\w+)\\s*,`), `${prefix} ${field}`)[1] : field
    return `--${prefix}-${field.replaceAll('_', '-')}:${schemeColor(role)}`
  }).join(';')
}

const typography = librarySource('typography')
const shape = librarySource('shape')

function typeStyle(field: string) {
  const pattern = new RegExp(`\\b${field}:\\s*\\w+\\s*=\\s*style\\(\\s*([\\d.]+),\\s*([\\d.]+),\\s*([\\d.]+),\\s*([\\d.-]+)`)
  const [, size, weight, line, tracking] = sourceMatch(typography, pattern, field)
  return { size: Number(size), weight: Number(weight), lineHeight: Number(line) / Number(size), tracking: Number(tracking) / Number(size) }
}

const layout = librarySource('layout')
const bodyLarge = typeStyle('body_large')

function font(role: string) {
  const { size, weight, lineHeight } = typeStyle(role)
  return `${weight} ${size / bodyLarge.size}rem/${lineHeight} var(--font-family)`
}

const radio = librarySource('components/radio_button')
const radioIcon = defaultNumber(radio, 'ICON_SIZE_DP')
const radioSize = radioIcon + 2 * defaultNumber(radio, 'PADDING_DP')
const toggle = librarySource('components/switch')

function controlStyles() {
  const divider = librarySource('components/divider')
  const thickness = defaultNumber(divider, 'THICKNESS_DP')
  const role = sourceMatch(divider, /color_scheme\.(\w+)/, 'divider color')[1]
  const target = defaultNumber(layout, 'MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP')
  const { corner, space } = geometry(layout, bodyLarge.size)
  return `\n.preview {
  ${previewColors('sample', ['primary', 'on_primary', 'secondary_container', 'on_secondary_container', 'on_surface', 'on_surface_variant', 'surface_container', 'surface_container_low'])};
  --sample-label: ${font('label_large')};
  --sample-inset: ${space('Space200').replace('em', 'rem')};
  --sample-corner: ${corner('MEDIUM').replace('em', 'rem')};
  --control-target: ${target}px;
}
.preview .radio {
  ${previewColors('radio', ['selected', 'unselected'], radio)};
}
.preview.switches {
  ${previewColors('switch', ['checked_track', 'checked_thumb', 'unchecked_track', 'unchecked_thumb', 'unchecked_border'], toggle)};
}
.preview.dividers {
  --sample-divider: ${thickness}px solid ${schemeColor(role)};
}
.preview .control-sample {
  background: ${schemeColor('surface_container_lowest')};
  color: ${schemeColor('on_surface')};
  font: ${font('body_medium')};
}
.preview .indicator-pair {
  ${previewColors('indicator', ['primary', 'primary_container', 'on_primary_container'])};
}
.preview .indicator-stack {
  ${previewColors('indicator', ['primary', 'secondary_container'])};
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

function spaceDp(token: string) {
  return Number(sourceMatch(layout, new RegExp(`Self::${token}\\s*=>\\s*([0-9.]+)`), token)[1])
}

function dimension(source: string, field: string) {
  const token = source.match(new RegExp(`\\b${field}:\\s*f32\\s*=\\s*(?:MeasurementToken|Space)::(Space\\d+)\\.dp\\(\\)`))
  return token ? spaceDp(token[1]) : defaultNumber(source, field)
}

// Scale each illustration's dimensions with its text size.
function geometry(defaults: string, size: number) {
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
  return `\n.preview.icon-buttons {
  --icon-button-size: ${number(button, 'height_dp')};
  --icon-button-glyph: ${number(iconButton, 'icon_size_dp')};
  --icon-button-corner: ${corner('MEDIUM')};
}
.preview.split-buttons {
  gap: ${dimension(split, 'SPACING_DP')}px;
  --split-inner: ${inner};
  --split-leading: ${space(start)} ${space(end)};
  --split-trailing: ${number(split, 'trailing_padding_dp')};
  --split-secondary-icon: ${number(split, 'trailing_icon_size_dp')};
}
.preview:is(.split-buttons, .toggle-buttons) {
  --button-icon: ${number(button, 'icon_size_dp')};
  --button-gap: ${space(gap)};
}
.preview:is(.split-buttons, .toggle-buttons, .button-groups) {
  --button-height: ${number(button, 'height_dp')};
}
.preview.button-groups {
  --group-gap: ${dimension(group, 'CONNECTED_SPACE_BETWEEN_DP')}px;
  --group-inner: ${corner('SMALL')};
}
.preview:is(.floating-action-buttons, .extended-fabs) {
  ${previewColors('fab', ['container', 'content'], fab)};
}
.preview.floating-action-buttons {
  --fab-height: ${fabSize('height_dp', 'Medium')};
  --fab-icon: ${fabSize('icon_size_dp', 'Medium')};
  --fab-radius: ${item.corner('LARGE_INCREASED').replace('em', 'rem')};
}
.preview.extended-fabs {
  --fab-height: ${fabSize('height_dp', 'SmallExtended')};
  --fab-icon: ${fabSize('icon_size_dp', 'SmallExtended')};
  --fab-radius: ${item.corner('LARGE').replace('em', 'rem')};
  --fab-inset: ${item.space(fabToken('horizontal_padding_dp', 'SmallExtended').split('.')[0])};
  --fab-gap: ${item.space(fabToken('icon_label_space_dp', 'SmallExtended').split('.')[0])};
  --fab-font: ${font('title_medium')};
}
.preview.fab-menu {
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
  return `\n.preview .segments {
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
  return `\n.preview .vertical-menu {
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
  function itemStyles(type: string, gap: string) {
    const defaults = sourceMatch(navigation, new RegExp(`impl ${type}ItemDefaults\\s*\\{([\\s\\S]*?)\\n\\}`), type)[1]
    return `--nav-icon: ${em(dimension(defaults, 'ICON_SIZE_DP'))};
  --nav-indicator-width: ${em(dimension(defaults, 'INDICATOR_WIDTH_DP'))};
  --nav-indicator-height: ${em(dimension(defaults, 'INDICATOR_HEIGHT_DP'))};
  --nav-label-gap: ${em(dimension(defaults, gap))};`
  }
  return `\n.preview .destinations {
  ${colors};
  font-size: ${rem(label.size)};
  font-weight: ${label.weight};
  line-height: ${label.lineHeight};
  letter-spacing: ${label.tracking}em;
}
.preview .bar {
  ${itemStyles('ShortNavigationBar', 'ICON_LABEL_SPACE_DP')}
  --nav-height: ${rem(dimension(bar, 'CONTAINER_HEIGHT_DP'))};
  background: ${schemeColor(barSurface)};
}
.preview .rail {
  ${itemStyles('WideNavigationRail', 'TOP_ICON_LABEL_SPACE_DP')}
  --nav-height: ${em(dimension(rail, 'COLLAPSED_ITEM_MIN_HEIGHT_DP'))};
  width: ${rem(dimension(rail, 'COLLAPSED_WIDTH_DP'))};
  gap: ${em(dimension(rail, 'ITEM_VERTICAL_SPACE_DP'))};
  background: ${schemeColor(railSurface)};
}\n`
}

function navigationPreview(kind: 'bar' | 'rail') {
  const items = [['trails', 'Trails'], ['camp', 'Camps'], ['heart', 'Saved']].map(([name, label], i) =>
    `<div${i === 0 ? ' class="selected"' : ''}><span>${icon(name)}</span>${label}</div>`)
  return `<div class="destinations ${kind}">${items.join('')}</div>`
}

function appBarStyles() {
  const top = librarySource('components/app_bar/top')
  const bottom = librarySource('components/app_bar/bottom')
  const { spacing } = geometry(bottom, bodyLarge.size)
  const height = defaultNumber(top, 'EXPANDED_HEIGHT_DP')
  const padding = sourceMatch(librarySource('components/app_bar/top/layout'), /let side = dp\(([\d.]+)\)/, 'top bar padding')[1]
  const iconSize = sourceMatch(librarySource('components/icon_button'), /ButtonSize::Small \| ButtonSize::Medium => ([\d.]+)/, 'small icon')[1]
  const container = sourceMatch(bottom, /color_scheme\.(\w+)/, 'bottom bar container')[1]
  return `\n.preview:is(.app-bars, .floating-toolbars) {
  --app-bar-icon: ${iconSize}px;
}
.preview:is(.app-bars, .bottom-sheets) {
  --app-bar-title-font: ${font('title_large')};
}
.preview .top-bar {
  ${previewColors('top-bar', ['container', 'navigation_icon', 'title', 'subtitle', 'action_icon'], top)};
  --top-bar-height: max(${height}px, ${height / bodyLarge.size}rem);
  --top-bar-padding: ${padding}px;
  --app-bar-subtitle-font: ${font('label_medium')};
}
.preview .bottom-bar {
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
  return `\n.preview .sheet-sample {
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
  return `<div class="indicator-pair">${containedOnly ? '' : plain}<svg class="indicator-contained" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><rect width="${width}" height="${height}" rx="${Math.min(width, height) / 2}"/>${glyph}</svg></div>`
}

function inputStyles() {
  const search = librarySource('components/search')
  const field = librarySource('components/text_field/defaults')
  const chip = librarySource('components/chip/defaults')
  const wheel = librarySource('components/scroll_field')
  const time = librarySource('components/time_picker')
  const { corner } = geometry(field, bodyLarge.size)
  const size = (src: string, key: string) => `${dimension(src, key) / bodyLarge.size}rem`
  return `\n.preview.search {
  ${previewColors('search', ['container', 'placeholder'], search)};
  --search-height: ${size(search, 'INPUT_FIELD_HEIGHT_DP')};
  --search-inset: ${size(search, 'HORIZONTAL_PADDING_DP')};
}
.preview:is(.search, .text-fields) {
  --input-font: ${font('body_large')};
}
.preview.floating-toolbars {
  --toolbar-height: ${size(librarySource('components/floating_toolbar'), 'CONTAINER_SIZE_DP')};
}
.preview.text-fields {
  ${previewColors('field', ['input', 'container'], field)};
  --field-gap: ${size(field, 'CONNECTED_GAP_DP')};
  --field-height: ${size(field, 'MIN_HEIGHT_DP')};
  --field-inner: ${size(field, 'CONNECTED_INNER_CORNER_DP')};
  --field-outer: ${size(field, 'CONNECTED_OUTER_CORNER_DP')};
  --field-label: ${font('body_small')};
  --field-padding: ${size(field, 'PADDING_DP')};
}
.preview.chips {
  --chip-height: ${size(chip, 'HEIGHT_DP')};
  --chip-inset: ${size(chip, 'HORIZONTAL_SPACING_DP')};
  --chip-gap: ${size(chip, 'COMPACT_HORIZONTAL_SPACING_DP')};
  --chip-icon: ${size(chip, 'ICON_SIZE_DP')};
}
.preview.scroll-field {
  ${previewColors('wheel', ['container', 'content', 'selected_content'], wheel)};
  --wheel-height: ${size(wheel, 'SCROLL_FIELD_HEIGHT_DP')};
  --wheel-step: ${size(wheel, 'ITEM_HEIGHT_DP')};
  --wheel-type: ${font('display_medium')};
  --wheel-selected: ${font('display_large_emphasized')};
  --wheel-corner: ${corner('LARGE').replace('em', 'rem')};
}
.preview.time-pickers {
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
  return `<div class="indicator-stack"><svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" fill="none" stroke-width="${stroke}" stroke-linecap="round"><circle class="indicator-track" cx="${size / 2}" cy="${size / 2}" r="${radius}" stroke-dasharray="${trackLength} ${Math.PI * 2 * radius}" transform="rotate(${trackStart} ${size / 2} ${size / 2})"/><path class="indicator-active" d="${ring}"/></svg><svg class="indicator-linear" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" fill="none" stroke-width="${stroke}" stroke-linecap="round"><path class="indicator-track" d="M${end + gap + stroke} ${height / 2}H${width - stroke / 2}"/><path class="indicator-active" d="${line}"/><circle class="indicator-stop" cx="${width - stop / 2}" cy="${height / 2}" r="${stop / 2}" stroke="none"/></svg></div>`
}

// Static illustrations share the Rune roles and dimensions. Live drawing and
// inspection require the Rune canvas, mounted only in the playground.
function plotStyles() {
  const { corner, space, em } = geometry('', bodyLarge.size)
  const frame = librarySource('extended/visualization/frame')
  const columns = librarySource('extended/column_chart/defaults')
  const trend = librarySource('extended/trend_chart/mod')
  const grid = librarySource('extended/intensity_grid/mod')
  const capacity = librarySource('extended/capacity_indicator/mod')
  const label = typeStyle('label_large')
  const axis = typeStyle('label_small')
  const unit = typeStyle('body_small')
  const value = typeStyle('headline_medium_emphasized')
  return `\n.preview .plot {
  ${previewColors('plot', ['primary_container', 'secondary', 'tertiary', 'outline', 'outline_variant', 'surface_container_highest'])};
  --plot-radius: ${corner('LARGE_INCREASED')};
  --plot-inset: ${em(dimension(frame, 'INSET'))};
  --plot-spacing: ${space('Space100')};
  --column-height: ${em(dimension(columns, 'PLOT_HEIGHT'))};
  --plot-gap: ${em(dimension(columns, 'GAP'))};
  --plot-corner: ${corner('SMALL')};
  --trend-height: ${em(dimension(trend, 'PLOT_HEIGHT'))};
  --trend-line: ${dimension(trend, 'LINE_WIDTH')}px;
  --trend-guide: ${dimension(trend, 'GUIDE_WIDTH')}px;
  --plot-marker: ${em(dimension(trend, 'MARKER_SIZE'))};
  --plot-cell: ${em(dimension(grid, 'MIN_SQUARE_DP'))};
  --plot-axis: ${axis.weight} ${em(axis.size)}/${axis.lineHeight} var(--font-family);
  --cell-gap: ${em(dimension(grid, 'GAP_DP'))};
  --segment-gap: ${em(dimension(capacity, 'GAP_DP'))};
  --segment-radius: ${corner('EXTRA_SMALL')};
  --capacity-height: ${em(dimension(capacity, 'LINEAR_HEIGHT_DP'))};
  --category-gap: ${em(dimension(capacity, 'CHIP_GAP_DP'))};
  --capacity-value: ${value.weight} ${em(value.size)}/${value.lineHeight} var(--font-family);
  --capacity-unit: ${unit.weight} ${em(unit.size)}/${unit.lineHeight} var(--font-family);
  --capacity-label: ${label.weight} ${em(label.size)}/${label.lineHeight} var(--font-family);
}\n`
}

function columnPreview() {
  const tracks = [40, 68, 54, 85, 30, 100, 72].map(height => `<i style="--value:${height}%"></i>`)
  return `<div class="plot"><div class="tracks">${tracks.join('')}</div></div>`
}

function trendPreview() {
  const line = 'M0 90C18 90 22 52 40 52S62 73 80 73S105 24 120 24S146 49 160 49S185 68 200 68S226 16 240 16'
  return `<div class="plot"><div class="trend">
    <svg viewBox="0 0 240 120" preserveAspectRatio="none">
      <linearGradient id="trend-fill" x2="0" y2="1"><stop stop-color="var(--plot-primary-container)"/><stop offset="1" stop-color="var(--plot-primary-container)" stop-opacity="0"/></linearGradient>
      <path d="${line}V120H0Z" fill="url(#trend-fill)"/>
      <path d="M120 0V120" stroke="var(--plot-outline-variant)" stroke-width="var(--trend-guide)" stroke-dasharray="4 4" vector-effect="non-scaling-stroke"/>
      <path d="${line}" fill="none" stroke="var(--sample-primary)" stroke-width="var(--trend-line)" stroke-linecap="round" vector-effect="non-scaling-stroke"/>
    </svg>
  </div></div>`
}

function intensityPreview() {
  // Thirteen weeks starting on Monday, June 1, 2026.
  const grid = Array.from({ length: 13 * 7 }, (_, i) => {
    const day = 151 + Math.floor(i / 13) + (i % 13) * 7
    const count = Math.max(0, (day * 17 + day * day * 3 + Math.floor(day / 7) * 11) % 23 - 6)
    return `<i style="--intensity:${Math.ceil(count / 4) * 25}%"></i>`
  })
  return `<div class="plot"><div class="matrix">${grid.join('')}<span>Jun</span><span>Jul</span><span>Aug</span></div></div>`
}

function capacityPreview() {
  return `<div class="plot"><div><strong>96 of 128</strong> <small>GB</small></div>
    <div class="usage"><i></i><i></i><i></i><i></i></div>
    <div class="categories"><span>Photos: 64</span><span>Apps: 24</span><span>Mail: 8</span></div>
  </div>`
}

export const previewStyles = [
  controlStyles(), actionStyles(), listStyles(), menuStyles(),
  navigationStyles(), appBarStyles(), sheetStyles(), inputStyles(), plotStyles(),
].join('')

export type Preview = [key: string, symbol: string, module: string, preview: string]
export const extendedPreviews: Preview[] = [
  ['column-charts', 'ColumnChart', 'column_chart', columnPreview()],
  ['trend-charts', 'TrendChart', 'trend_chart', trendPreview()],
  ['intensity-grids', 'IntensityGrid', 'intensity_grid', intensityPreview()],
  ['capacity-indicators', 'CapacityIndicator', 'capacity_indicator', capacityPreview()],
]
export const materialPreviews: Preview[] = [
  ['buttons', 'Button', 'button', `<span>${icon('check')}Save</span><span>Cancel</span>`],
  ['icon-buttons', 'IconButton', 'icon_button', `<span>${icon('heart')}</span><span>${icon('bookmark')}</span><span>${icon('star')}</span>`],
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
  ['switches', 'Switch', 'switch', `<div class="control-sample"><div>Trails${switchGlyph(true)}</div><div>Bike routes${switchGlyph(false)}</div></div>`],
]
