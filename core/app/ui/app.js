const STAGES = [
  ['queued', 'Queued'], ['intake', 'Intake'], ['ready', 'Ready'], ['planning', 'Planning'], ['building', 'Building'], ['reviewing', 'Reviewing'],
  ['approving', 'Approving'], ['needs-human', 'Needs human'], ['merged', 'Merged'], ['reviewed', 'Reviewed'],
  ['watching', 'Watching'], ['watched', 'Watched'], ['paused', 'Paused'], ['stopped', 'Stopped'],
]
const ACTIVE = ['intake', 'planning', 'building', 'reviewing', 'approving'] // one for each of STEPS
const GROUPS = [
  ['Needs you', ['needs-human']], ['Intake', ['intake']], ['Up next', ['queued', 'ready', 'paused']],
  ['In progress', ['planning', 'building']], ['In review', ['reviewing', 'approving', 'watching']],
  ['Done', ['merged', 'reviewed', 'watched', 'stopped']],
]
const REVIEW_OVER = ['reviewed', 'watching', 'watched'] // only for PRs that the factory didn't open
const HALTED = ['paused', 'stopped'] // nothing runs, and the board doesn't say how far they were
const STEPS = ['Intake', 'Plan', 'Build', 'Review', 'Approve']
const RECENT = 5 // done jobs to show before "older"
const QUIET = 5 // minutes without a step until a builder's card says so
const REVIEWERS = [['ui-ux', 'UI / UX'], ['security', 'Security'], ['code', 'Code']]
// reason_words in src/main.rs says the same in notifications, and must match
const REASONS = { input: 'Needs your answer', review: 'Stuck after review', pr: 'PR waiting for you', problem: 'Something failed', broken: 'Broke the base branch' }
const MARKS = { pass: '✓', changes: '✕', running: '●', waiting: '–' }
// 24 x 24 paths. The marks are from Simple Icons (CC0).
const TICKET_ICONS = {
  github: 'M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12',
  linear: 'M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z',
  jira: 'M11.571 11.513H0a5.218 5.218 0 0 0 5.232 5.215h2.13v2.057A5.215 5.215 0 0 0 12.575 24V12.518a1.005 1.005 0 0 0-1.005-1.005zm5.723-5.756H5.736a5.215 5.215 0 0 0 5.215 5.214h2.129v2.058a5.218 5.218 0 0 0 5.215 5.214V6.758a1.001 1.001 0 0 0-1.001-1.001zM23.013 0H11.455a5.215 5.215 0 0 0 5.215 5.215h2.129v2.057A5.215 5.215 0 0 0 24 12.483V1.005A1.001 1.001 0 0 0 23.013 0Z',
  other: 'M1 5H23V9.5A2.5 2.5 0 0 0 23 14.5V19H1V14.5A2.5 2.5 0 0 0 1 9.5ZM3 7V7.97A4.5 4.5 0 0 1 3 16.03V17H21V16.03A4.5 4.5 0 0 1 21 7.97V7Z',
}
const CLAUDE_ICON = 'm4.7144 15.9555 4.7174-2.6471.079-.2307-.079-.1275h-.2307l-.7893-.0486-2.6956-.0729-2.3375-.0971-2.2646-.1214-.5707-.1215-.5343-.7042.0546-.3522.4797-.3218.686.0608 1.5179.1032 2.2767.1578 1.6514.0972 2.4468.255h.3886l.0546-.1579-.1336-.0971-.1032-.0972L6.973 9.8356l-2.55-1.6879-1.3356-.9714-.7225-.4918-.3643-.4614-.1578-1.0078.6557-.7225.8803.0607.2246.0607.8925.686 1.9064 1.4754 2.4893 1.8336.3643.3035.1457-.1032.0182-.0728-.164-.2733-1.3539-2.4467-1.445-2.4893-.6435-1.032-.17-.6194c-.0607-.255-.1032-.4674-.1032-.7285L6.287.1335 6.6997 0l.9957.1336.419.3642.6192 1.4147 1.0018 2.2282 1.5543 3.0296.4553.8985.2429.8318.091.255h.1579v-.1457l.1275-1.706.2368-2.0947.2307-2.6957.0789-.7589.3764-.9107.7468-.4918.5828.2793.4797.686-.0668.4433-.2853 1.8517-.5586 2.9021-.3643 1.9429h.2125l.2429-.2429.9835-1.3053 1.6514-2.0643.7286-.8196.85-.9046.5464-.4311h1.0321l.759 1.1293-.34 1.1657-1.0625 1.3478-.8804 1.1414-1.2628 1.7-.7893 1.36.0729.1093.1882-.0183 2.8535-.607 1.5421-.2794 1.8396-.3157.8318.3886.091.3946-.3278.8075-1.967.4857-2.3072.4614-3.4364.8136-.0425.0304.0486.0607 1.5482.1457.6618.0364h1.621l3.0175.2247.7892.522.4736.6376-.079.4857-1.2142.6193-1.6393-.3886-3.825-.9107-1.3113-.3279h-.1822v.1093l1.0929 1.0686 2.0035 1.8092 2.5075 2.3314.1275.5768-.3218.4554-.34-.0486-2.2039-1.6575-.85-.7468-1.9246-1.621h-.1275v.17l.4432.6496 2.3436 3.5214.1214 1.0807-.17.3521-.6071.2125-.6679-.1214-1.3721-1.9246L14.38 17.959l-1.1414-1.9428-.1397.079-.674 7.2552-.3156.3703-.7286.2793-.6071-.4614-.3218-.7468.3218-1.4753.3886-1.9246.3157-1.53.2853-1.9004.17-.6314-.0121-.0425-.1397.0182-1.4328 1.9672-2.1796 2.9446-1.7243 1.8456-.4128.164-.7164-.3704.0667-.6618.4008-.5889 2.386-3.0357 1.4389-1.882.929-1.0868-.0062-.1579h-.0546l-6.3385 4.1164-1.1293.1457-.4857-.4554.0608-.7467.2307-.2429 1.9064-1.3114Z'
const $ = (id) => document.getElementById(id)

/** Creates an element. Text is always set as text, never as HTML. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props)
  node.append(...children.filter((c) => c != null))
  return node
}

/** Makes a node one image to a screen reader, with a name. */
function image(node, name) {
  node.setAttribute('role', 'img')
  node.setAttribute('aria-label', name)
  return node
}

const isHttps = (url) => /^https:\/\//.test(url ?? '')

/** The key in TICKET_ICONS for a ticket's address. Only the host counts, and a bad address is "other". */
function ticketTool(url) {
  if (!isHttps(url) || !URL.canParse(url)) return 'other'
  const host = new URL(url).hostname
  if (host === 'github.com') return 'github'
  if (host === 'linear.app') return 'linear'
  return host.endsWith('.atlassian.net') ? 'jira' : 'other'
}

/** An icon that screen readers skip, from a 24 x 24 path. */
function icon(d) {
  const [svg, path] = ['svg', 'path'].map((tag) => document.createElementNS('http://www.w3.org/2000/svg', tag))
  svg.setAttribute('class', 'line-icon')
  svg.setAttribute('viewBox', '0 0 24 24')
  svg.setAttribute('fill', 'currentColor')
  svg.setAttribute('aria-hidden', 'true')
  path.setAttribute('d', d)
  svg.append(path)
  return svg
}

const stageName = (job) => STAGES.find(([stage]) => stage === job.stage)?.[1] ?? job.stage

/** Asks the app's Rust side. It only knows the projects on its list. */
const call = (command, args) => window.__TAURI__.core.invoke(command, args)
const inProject = (command, args) => call(command, { root, ...args })

// ---- Board ---------------------------------------------------------------

let jobs = []
let lastBoard = ''
let root = '' // the folder of the project that is shown
let project = '' // its name
let picked = 0 // when `factory app` last chose a project
let connected = false
let requests = [] // sent, and not yet taken by the session
let waiting = 0
let builders = {} // what the builders that are at work do now, by job
let models = {} // the names of the models that are at work now, with their effort, by job
let totals = {} // what the agents of each job have used so far, in words

function renderTitle() {
  document.title = `${waiting ? `(${waiting}) ` : ''}${project ? `${project} · ` : ''}Software Factory`
}

/** Fills the list of projects, and follows `factory app`, which chooses one. */
async function loadProjects() {
  const all = await call('projects')
  const known = all.projects.some((p) => p.root === root)
  if (!known || all.at > picked) {
    const next = all.projects.find((p) => p.root === all.selected) ?? all.projects.find((p) => p.there) ?? all.projects[0]
    picked = all.at ?? 0
    if (next && next.root !== root) show(next.root)
    if (!next) root = ''
  }
  const list = JSON.stringify([all.projects, root])
  const select = $('project')
  if (select.dataset.list === list || document.activeElement === select && known) return
  select.dataset.list = list
  select.hidden = !all.projects.length
  select.replaceChildren(...all.projects.map((p) => {
    const more = !p.there ? ' (gone)' : p.waiting && p.root !== root ? ` (${p.waiting})` : ''
    return el('option', { value: p.root, textContent: p.name + more, title: p.root, selected: p.root === root })
  }))
  project = all.projects.find((p) => p.root === root)?.name ?? ''
}

function show(next) {
  root = next
  lastBoard = ''
  jobs = []
  $('auto').disabled = true // until it shows this project's setting
  if ($('dialog').open) $('dialog').close()
}

$('project').onchange = (e) => {
  show(e.target.value)
  e.target.dataset.list = ''
  poll()
}

/** The number of steps done, and if the next one is where the job is now. */
function progress(job) {
  if (job.stage === 'queued') return [job.waitsFor ? 2 : 0, false]
  if (job.stage === 'ready') return [1, false]
  if (job.stage !== 'needs-human') return [ACTIVE.indexOf(job.stage), true]
  const known = { input: 0, review: 3, pr: 4 }[job.reason]
  if (known != null) return [known, true]
  // The board doesn't say where a job failed: guess from what it has
  if (job.rounds?.length) return [3, true]
  return job.branch ? [2, true] : [0, false]
}

function progressBar(job) {
  const [done, lit] = progress(job)
  const name = lit ? `${STEPS[done]}, step ${done + 1} of ${STEPS.length}` : `${STEPS.slice(0, done).join(' and ') || 'no steps'} done`
  return image(el('div', { className: 'bar' }, ...STEPS.map((_, i) =>
    el('span', { className: i < done ? 'done' : i === done && lit ? 'current' : '' }))), `Progress: ${name}`)
}

function ago(date) {
  const minutes = Math.floor((Date.now() - new Date(date)) / 60000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours} h ago`
  const days = Math.floor(hours / 24)
  return `${days} ${days === 1 ? 'day' : 'days'} ago`
}

/** A date from the board, or null if it isn't one. */
function readDate(text) {
  // Browsers also read a date into text such as "job 12", so check the format first
  const date = new Date(/^\d{4}-\d\d-\d\d/.test(text) ? text : NaN)
  return isNaN(date) ? null : date
}

/** If the job's merge broke the base branch, and that doesn't pass again yet. Older boards have no `broken`. */
const isBroken = (job) => job.stage === 'merged' && job.broken === true

/** The note of a broken job, and the link of the failed check at its end. */
function brokenNote(job) {
  const [, what, url] = (job.note ?? '').match(/^(.*?):? (https:\/\/\S+)$/) ?? [null, job.note ?? '', null]
  return { what, url }
}

/** The stage, and a tag if the job's PR is being watched, or its merge broke the base branch. Older boards have no `watch`. */
function tags(job) {
  const stage = el('span', { className: 'stage', textContent: stageName(job) })
  if (isBroken(job)) return el('div', { className: 'tags' }, stage, el('span', { className: 'stage broke', textContent: REASONS.broken }))
  if (!job.watch || job.stage === 'merged') return stage
  const until = readDate(job.watch)
  const tag = el('span', { className: 'stage watched', textContent: until ? watchText(until) : 'Watched' })
  if (until) tag.dataset.until = until.toISOString()
  return el('div', { className: 'tags' }, stage, tag)
}

/** A watch ends at most 30 minutes after its time. If it is still on the board later, its session was closed. */
function watchText(until) {
  const now = new Date()
  if (now - until > 30 * 60000) return 'Watch paused'
  const day = until.toDateString() === now.toDateString() ? {} : { month: 'short', day: 'numeric' }
  return `Watched until ${until.toLocaleString([], { ...day, hour: '2-digit', minute: '2-digit' })}`
}

function age(job) {
  const date = readDate(job.updated)
  if (!date) return null
  return el('time', { dateTime: date.toISOString(), title: date.toLocaleString(), textContent: ago(date) })
}

function updateAges() {
  for (const node of document.querySelectorAll('time')) {
    const text = ago(node.dateTime)
    if (node.textContent !== text) node.textContent = text
  }
  for (const node of document.querySelectorAll('[data-until]')) {
    const text = watchText(new Date(node.dataset.until))
    if (node.textContent !== text) node.textContent = text
  }
}

/** A step of a builder in one of its two forms, `doing` or `done`. The builder's own text has no verb. */
function stepParts(step, form) {
  if (step.text) return [`“${step.text}”`]
  return step.code ? [`${step[form]} `, el('code', { textContent: step.code })] : [step[form]]
}

function duration(minutes) {
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`
}

/** Fills the line about the builder on each card in place, so that focus and tooltips stay. */
function updateActivity() {
  const since = (date) => Math.max(0, Math.floor((Date.now() - new Date(date)) / 60000))
  for (const node of $('board').querySelectorAll('[data-builder]')) {
    const now = builders[node.dataset.builder]
    node.hidden = !now
    if (!now) continue
    const quiet = Math.min(since(now.start), now.last ? since(now.last) : Infinity)
    const time = duration(since(now.start))
    const hint = quiet >= QUIET ? `No activity for ${duration(quiet)}` : ''
    const shown = JSON.stringify([now.step, time, hint])
    if (node.dataset.shown === shown) continue
    node.dataset.shown = shown
    const part = (text) => el('span', { className: 'part' }, el('span', { className: 'dot', textContent: ' · ' }), text)
    const what = el('span', { className: 'what' }, ...(now.step ? stepParts(now.step, 'doing') : ['Starting']))
    node.replaceChildren(el('div', {}, el('span', { className: `now${hint ? ' quiet' : ''}` }, what, part(time)), hint ? part(hint) : null))
  }
}

/** Fills the line about the model and its effort on each card in place, as updateActivity does. */
function updateModels() {
  for (const node of $('board').querySelectorAll('[data-model]')) {
    const names = (models[node.dataset.model] ?? []).join(', ')
    if ((node.dataset.shown ?? '') === names) continue
    node.dataset.shown = names
    node.hidden = !names
    node.replaceChildren(...(names ? [icon(CLAUDE_ICON), el('span', { textContent: names })] : []))
  }
}

/** Fills the number of tokens on each card in place, as updateActivity does. */
function updateTokens() {
  for (const node of $('board').querySelectorAll('[data-tokens]')) {
    const text = totals[node.dataset.tokens] ?? ''
    if (node.textContent === text) continue
    node.textContent = text
    node.hidden = !text
  }
}

/** The ticket, the PR and the check that a merge broke, or null without any. Only https:// addresses become links. The ticket's icon is optional. */
function links(job, withIcon = false) {
  const link = (key, href, textContent) => {
    const a = el('a', { href, textContent })
    a.dataset.key = key
    a.dataset.job = job.id
    return a
  }
  const { id, url } = job.ticket ?? {}
  const ticket = id ? (isHttps(url) ? link('ticket', url, id) : el('span', { textContent: id })) : null
  if (ticket && withIcon) {
    ticket.className = 'with-icon'
    ticket.prepend(icon(TICKET_ICONS[ticketTool(url)]))
  }
  const pr = isHttps(job.pr) ? link('pr', job.pr, 'Open PR') : null
  const failed = isBroken(job) ? brokenNote(job).url : null
  const check = isHttps(failed) ? link('check', failed, 'Open failed check') : null
  return ticket || pr || check ? el('div', { className: 'links' }, ticket, pr, check) : null
}

function latestRound(job) {
  const round = job.rounds?.at(-1)
  if (!round) return null
  return el('div', { className: 'round' }, el('span', { textContent: `Round ${job.rounds.length}` }), ...REVIEWERS.map(([key, name]) => {
    const known = HALTED.includes(job.stage) ? ['pass', 'changes'] : ['pass', 'changes', 'running']
    const state = known.includes(round[key]) ? round[key] : 'waiting'
    const text = `${name}: ${state === 'waiting' && [...REVIEW_OVER, ...HALTED].includes(job.stage) ? 'no verdict' : state}`
    const mark = el('span', { className: `icon ${state}`, textContent: MARKS[state] })
    return image(el('span', { className: 'review', title: text }, mark, name), text)
  }))
}

function card(job) {
  const broken = isBroken(job)
  const merged = job.stage === 'merged' && !broken // one line is enough
  const name = job.title || job.id
  const title = el('button', { className: 'title', textContent: name, title: merged ? name : '' })
  title.dataset.key = 'title'
  title.dataset.job = job.id
  const node = el('article', { className: `card ${broken ? 'broken' : job.stage}`, onclick: (e) => e.target.closest('a, .btn') || openJob(job.id) }, title)
  node.style.viewTransitionName = `job-${job.id}`
  if (merged) {
    node.append(age(job) ?? '')
    return node
  }
  const used = el('span', { className: 'tokens', hidden: true, title: 'Input, output and cache writes of this job’s agents. Cache reads aren’t counted.' })
  used.dataset.tokens = job.id
  node.append(el('div', { className: 'meta' }, tags(job), el('div', { className: 'used' }, used, age(job))))
  if (broken) {
    node.append(el('div', { className: 'why', textContent: brokenNote(job).what }))
    for (const [key, what] of [['fixes', 'Its fix'], ['revert', 'Its revert']]) {
      const other = jobs.find((j) => j[key] === job.id && !['merged', 'stopped'].includes(j.stage))
      if (other) node.append(el('div', { className: 'sub', textContent: `${what} is under way: ${other.title || other.id}` }))
    }
    node.append(links(job, true) ?? '')
    const actions = buttons(job)
    if (actions.length) node.append(el('div', { className: 'actions' }, ...actions))
    return node
  }
  // The steps don't apply to a PR that is only reviewed or watched, or that undoes a merge
  if (!job.external && !job.revert && !HALTED.includes(job.stage)) node.append(progressBar(job))
  const model = el('div', { className: 'model', hidden: true })
  model.dataset.model = job.id
  const activity = el('div', { className: 'activity', hidden: true })
  activity.dataset.builder = job.id
  node.append(model, activity, latestRound(job) ?? '')
  if (job.stage === 'queued' && job.waitsFor) node.append(el('div', { className: 'sub', textContent: `Waits for ${job.waitsFor}` }))
  if (job.stage === 'needs-human') {
    node.append(el('div', { className: 'why' }, el('b', { textContent: REASONS[job.reason] ?? 'Needs you' }), job.note))
  }
  if ([...REVIEW_OVER, ...HALTED].includes(job.stage) && job.note) node.append(el('div', { className: 'sub', textContent: job.note }))
  node.append(links(job, true) ?? '')
  const actions = ON_CARD.includes(job.stage) ? buttons(job, IN_PANEL) : []
  if (actions.length) node.append(el('div', { className: 'actions' }, ...actions))
  return node
}

function doneRows(list, open) {
  const first = list.filter(isBroken).map(card) // these need the user, so they never go to "older"
  const rows = list.filter((job) => !isBroken(job)).map(card)
  if (rows.length <= RECENT) return [...first, ...rows]
  const summary = el('summary', { textContent: `${rows.length - RECENT} older` })
  summary.dataset.key = 'older'
  return [...first, ...rows.slice(0, RECENT), el('details', { id: 'older', open }, summary, ...rows.slice(RECENT))]
}

/** Focuses a part of a job on the board, or its title if that part is gone, or "older" if the job is hidden there. */
function focusJob(id, key = 'title') {
  const nodes = [...$('board').querySelectorAll('[data-job]')].filter((n) => n.dataset.job === id)
  const visible = nodes.filter((n) => n.checkVisibility())
  const node = visible.find((n) => n.dataset.key === key) ?? visible[0] ?? nodes[0]?.closest('details')?.querySelector('summary')
  node?.focus()
}

function renderBoard() {
  const active = document.activeElement
  const { job, key } = $('board').contains(active) ? active.dataset : {}
  const olderOpen = $('older')?.open ?? false
  $('board').replaceChildren(...GROUPS.map(([name, stages]) => {
    const list = jobs.filter((j) => stages.includes(j.stage))
    const done = stages.includes('merged')
    if (done) list.reverse() // newest first
    const cls = `col${list.length ? '' : ' none'}${name === 'Needs you' && list.length ? ' alert' : ''}`
    return el('section', { className: cls }, el('h2', {}, name, el('span', { textContent: list.length || '' })),
      ...(done ? doneRows(list, olderOpen) : list.map(card)))
  }))
  updateActivity()
  updateModels()
  updateTokens()
  $('empty').hidden = jobs.length > 0
  if (job) focusJob(job, key)
  else if (key === 'older') $('older')?.querySelector('summary').focus()
}

let moving = null // the last transition of the board

/** Opens a dialog. Cards that still move would show over it, so they stop first. */
function showDialog(dialog) {
  moving?.skipTransition()
  dialog.showModal()
}

async function poll() {
  updateAges()
  try {
    await loadProjects()
    const from = root
    $('empty').textContent = root ? 'No jobs yet. Start one with New job.' : 'No projects yet. Type /factory:init in Claude Code to add one.'
    for (const id of ['new', 'next', 'intake', 'pr', 'settings']) $(id).disabled = !root
    if (!root) {
      showAuto({})
      $('board').replaceChildren()
      $('empty').hidden = false
      $('status').textContent = ''
      return
    }
    const before = switched
    const data = await inProject('load')
    if (from !== root) return // the user chose another project meanwhile
    ;({ connected, requests, builders, models, tokens: totals } = data)
    if (before === switched) showAuto(data) // or else it was read before the click
    showNotice(data)
    const text = JSON.stringify([data.jobs, requests])
    if (text !== lastBoard) {
      jobs = data.jobs
      const first = !lastBoard
      lastBoard = text
      // A transition is painted above everything, also above an open dialog
      if (first || !document.startViewTransition || document.querySelector('dialog[open]')) renderBoard()
      else {
        moving = document.startViewTransition(renderBoard)
        moving.ready.catch(() => {}) // it rejects when the transition is skipped
      }
    }
    updateActivity()
    updateModels()
    updateTokens()
    waiting = jobs.filter((j) => j.stage === 'needs-human' || isBroken(j) && j.commands?.includes('fix')).length
    const active = jobs.filter((j) => ACTIVE.includes(j.stage)).length
    $('status').className = ''
    $('status').textContent = `${active} active${waiting ? `, ${waiting} waiting for you` : ''}`
    renderTitle()
    if ($('dialog').open) await loadFiles()
  } catch (e) {
    $('status').className = 'bad'
    $('status').textContent = String(e.message ?? e)
    if (/gone/.test($('status').textContent)) {
      $('status').append(' ', el('button', { className: 'btn', textContent: 'Remove from the list', onclick: () => inProject('forget').then(poll) }))
    }
    if (!lastBoard) $('board').replaceChildren()
  }
}

// ---- What the user can do --------------------------------------------------

const ON_CARD = ['needs-human', 'ready', 'queued', 'watching', 'paused']
const IN_PANEL = ['pause', 'stop'] // only there, to keep the cards calm
const DO = {
  approve: { name: 'Approve', main: true, title: 'Merge this job?', ok: 'Approve and merge', text: 'The factory merges the base branch in, runs the checks, and then merges the PR.' },
  answer: { name: 'Answer', main: true, title: 'Answer the questions', ok: 'Send', words: 'Your answer', questions: true },
  rework: { name: 'Rework', title: 'What should change?', ok: 'Send back', words: 'Your feedback for the builder' },
  start: { name: 'Start', main: true, title: 'Start this job?', ok: 'Start', text: 'It is planned, built and reviewed.' },
  watch: { name: 'Watch', title: 'Watch this PR?', ok: 'Watch', text: 'For 2 hours, the factory fixes failed checks, conflicts and clear comments, pushes the fixes, and replies from your account.' },
  'stop-watch': { name: 'Stop watching', title: 'Stop watching this PR?', ok: 'Stop watching', text: 'A fix that isn’t pushed yet is kept in a branch.' },
  pause: { name: 'Pause', title: 'Pause this job?', ok: 'Pause', text: 'Its agents are stopped now. Its work so far stays, and you can resume it later.' },
  resume: { name: 'Resume', main: true, title: 'Resume this job?', ok: 'Resume', text: 'It goes back to where it was. Work that was cut off runs again when a slot is free.' },
  stop: { name: 'Stop', title: 'Stop this job for good?', ok: 'Stop for good', careful: true, text: 'This is final: the job can’t be resumed. Its worktree, branch, PR and ticket stay as they are.' },
  fix: { name: 'Fix', title: 'Fix what this merge broke?', ok: 'Start a fix', text: 'This starts a new job that repairs the base branch and keeps the change. It is planned, built and reviewed like any other job, so it takes longer than a revert.', words: 'What the builder should know (optional)' },
  revert: { name: 'Revert', title: 'Undo this merge?', ok: 'Open a revert PR', text: 'This opens a PR that undoes the merge. Nothing merges until you approve that PR.' },
  review: { name: 'Review again', title: 'Review this PR?', ok: 'Review', text: 'This may run its code on this computer. The result is posted on the PR from your account.' },
}

/** The buttons for a job, without those in `skip`, or that something was sent already. */
function buttons(job, skip = []) {
  const number = job.pr?.split('/').at(-1)
  const sent = requests.find((r) => r.target === job.id || job.external && r.target === number)
  if (sent) return [el('span', { className: 'sent', textContent: `${DO[sent.command]?.name ?? 'Request'} sent` })]
  return (job.commands ?? []).filter((c) => DO[c] && !skip.includes(c)).map((command) => {
    const b = el('button', { type: 'button', className: `btn${DO[command].main ? ' main' : ''}`, textContent: DO[command].name, onclick: () => askFor(job, command) })
    b.dataset.key = `do-${command}`
    b.dataset.job = job.id
    return b
  })
}

let submit = null

/** Opens the small dialog. `send` gets the fields by name, and what it throws is shown. With `careful`, Enter alone cancels. */
function ask({ title, ok, body, send, careful }) {
  $('ask-title').textContent = title
  $('ask-ok').textContent = ok
  $('ask-ok').disabled = false
  $('ask-error').textContent = ''
  $('ask-body').replaceChildren(...body)
  submit = send
  showDialog($('ask'))
  ;($('ask-body').querySelector('input, select, textarea') ?? $(careful ? 'ask-cancel' : 'ask-ok')).focus()
}

const field = (name, label, node, hint) => el('label', { className: 'wide' }, el('span', { textContent: label }), Object.assign(node, { name }), hint ? el('small', { textContent: hint }) : null)

async function askFor(job, command) {
  const { title, ok, text, words, questions, careful } = DO[command]
  const body = [el('div', { className: 'sub', textContent: job.title || job.id })]
  if (questions) {
    const intake = (await inProject('files', { id: job.id }).catch(() => ({})))['intake.md'] ?? ''
    const part = intake.split(/^## Questions\s*$/m)[1]?.split(/^## /m)[0]
    if (part) body.push(el('div', {}, ...markdown(part)))
  }
  if (text) body.push(el('div', { textContent: job.external && command === 'watch' ? `${text} This may run its code on this computer. The factory never merges it.` : text }))
  if (job.watch && IN_PANEL.includes(command)) body.push(el('div', { textContent: 'The watch ends. A fix that isn’t pushed yet is kept in a branch.' }))
  if (job.reason === 'review' && command === 'approve') body.push(el('div', { className: 'error', textContent: 'A reviewer still asks for changes. This merges it anyway.' }))
  if (job.revert && command === 'approve') body.push(el('div', { textContent: 'This PR undoes a merge. No reviewer looked at it.' }))
  if (words) body.push(field('words', words, el('textarea')))
  ask({ title, ok, body, careful, send: (f) => inProject('act', { command, target: job.id, words: f.words ?? '' }) })
}

$('ask').querySelector('form').onsubmit = async (e) => {
  e.preventDefault()
  $('ask-ok').disabled = true
  const sent = submit
  try {
    await sent(Object.fromEntries(new FormData(e.target)))
    if (submit === sent) $('ask').close()
    poll()
  } catch (error) {
    if (submit === sent) $('ask-error').textContent = String(error.message ?? error)
  }
  if (submit === sent) $('ask-ok').disabled = false // else another dialog is open by now
}
$('ask-cancel').onclick = () => $('ask').close()

$('new').onclick = () => ask({
  title: 'New job', ok: 'Create',
  body: [field('title', 'Title', el('input', { maxLength: 200, autocomplete: 'off' })), field('words', 'What should change, and how will you see that it is done?', el('textarea'))],
  send: (f) => inProject('act', { command: 'run', target: f.title, words: f.words }),
})

$('next').onclick = () => {
  const count = el('input', { type: 'number', min: 1, max: 50, step: 1, value: 1, autocomplete: 'off' })
  ask({
    title: 'Start the next jobs?', ok: 'Start',
    body: [
      field('words', 'How many jobs', count, 'From 1 to 50. Jobs that find no free slot wait in the queue.'),
      el('div', { textContent: 'It takes the first open lines of .factory/backlog.md, after it looked for new tickets.' }),
    ],
    send: (f) => inProject('act', { command: 'next', target: '', words: f.words }),
  })
  count.select() // so that typing 3 gives 3, and not 13
}

$('intake').onclick = () => ask({
  title: 'Look for new tickets?', ok: 'Look now', body: [el('div', { textContent: 'It takes in the open tickets that match your ticket settings, and checks if each is ready. Nothing is built until you start it, unless Auto start is on.' })],
  send: () => inProject('act', { command: 'intake', target: '', words: '' }),
})

$('pr').onclick = async () => {
  const from = root // `poll` can show another project meanwhile, where the number is another PR
  const says = (textContent) => el('option', { value: '', textContent, disabled: true })
  const search = el('input', { type: 'search', autocomplete: 'off' })
  const select = el('select', { required: true, size: 6 }, says('Loading…'))
  const missing = 'Choose a PR first.'
  const status = el('small')
  status.setAttribute('role', 'status')
  const send = async (f) => {
    if (!f.pr) throw new Error(missing) // the form doesn't check `required`
    await call('act', { root: from, command: f.command, target: f.pr, words: '' })
  }
  let list = [] // stays empty while loading and after an error
  const narrow = () => {
    if (!list.length) return
    const query = search.value.trim().toLowerCase()
    const chosen = select.value
    const matches = list.map((pr) => ({ value: String(pr.number), text: `#${pr.number} ${pr.title}` })).filter((pr) => pr.text.toLowerCase().includes(query))
    select.replaceChildren(...matches.map(({ value, text }) => el('option', { value, textContent: text, title: text })))
    select.value = chosen // chooses nothing if it no longer matches
    const all = list.length === 1 ? 'PR' : 'PRs'
    status.textContent = !query ? `${list.length} open ${all} to choose from.`
      : matches.length ? `${matches.length} of ${list.length} ${all} ${matches.length === 1 ? 'matches' : 'match'}.` : 'No open PR matches your search.'
  }
  search.oninput = () => {
    if ($('ask-error').textContent === missing) $('ask-error').textContent = ''
    narrow()
  }
  search.onkeydown = (e) => {
    if (e.key !== 'ArrowDown' || e.isComposing || !select.querySelector('option:enabled')) return
    e.preventDefault()
    if (select.selectedIndex < 0) select.selectedIndex = 0
    select.focus()
  }
  ask({ title: 'A PR that the factory didn’t open', ok: 'Go on', send, body: [
    field('search', 'Search by title or number', search), field('pr', 'Pull request', select), status,
    field('command', 'What to do', el('select', {}, el('option', { value: 'review-pr', textContent: 'Review it, and post the result' }), el('option', { value: 'watch-pr', textContent: 'Watch it: fix checks, conflicts and comments' }))),
    el('div', { textContent: 'Both may run its code on this computer, and post from your account. The factory never merges it.' }),
  ] })
  $('ask-ok').disabled = true
  status.textContent = 'Asking GitHub for the open PRs…'
  try {
    const pulls = await call('pulls', { root: from })
    if (submit !== send) return // another dialog was opened meanwhile
    list = pulls
    narrow()
    if (!list.length) {
      status.textContent = 'There is nothing to choose.'
      select.replaceChildren(says('No open PRs that the factory didn’t open'))
    }
    $('ask-ok').disabled = !list.length
  } catch (error) {
    if (submit !== send) return
    status.textContent = ''
    select.replaceChildren(says('The PRs couldn’t be loaded'))
    $('ask-error').textContent = String(error.message ?? error)
  }
}

let merges = false // if `merge` is `auto`
let switched = 0 // how often the switch was used

/** Shows on the switch if ready tickets start by themselves. */
function showAuto({ ready = false, autoStart = false, autoMerge = false }) {
  merges = autoMerge
  $('auto').disabled = !ready
  $('auto').setAttribute('aria-checked', autoStart)
  $('auto').querySelector('.state').textContent = autoStart ? 'On' : 'Off'
}

/** Changes the project in which the switch was clicked, also if the app shows another one meanwhile. */
async function setAuto(from, on) {
  await call('auto_start', { root: from, on })
  switched++
  if (from === root) showAuto({ ready: true, autoStart: on, autoMerge: merges })
}

$('auto').onclick = async () => {
  const from = root
  if ($('auto').getAttribute('aria-checked') !== 'true') {
    return ask({
      title: 'Start ready tickets automatically?', ok: 'Turn on',
      body: [
        el('div', { textContent: 'The factory starts the next ready ticket whenever a slot is free, until none is left. It doesn’t ask for each, and every ticket uses up your Claude usage. Tickets of outside authors still wait for you.' }),
        merges ? el('div', { textContent: 'Merge is on auto too, so a ticket can go all the way to a merge with nobody looking.' }) : '',
      ],
      send: () => setAuto(from, true),
    })
  }
  try {
    await setAuto(from, false)
    poll()
  } catch (e) {
    ask({ title: 'Turn auto start off?', ok: 'Turn off', body: [el('div', { textContent: 'Jobs that are under way go on.' })], send: () => setAuto(from, false) })
    $('ask-error').textContent = String(e.message ?? e)
  }
}

let noticeText = ''

/** Says what happens to requests, and what is missing. */
function showNotice({ ready }) {
  const wait = requests.length
  const say = !ready ? 'This project has no settings yet. Type /factory:init in Claude Code.'
    : connected ? (wait ? 'Sent. The Claude Code session is picking it up.' : '')
      : wait ? `No Claude Code session is connected, so ${wait === 1 ? '1 request waits' : `${wait} requests wait`}.` : 'No Claude Code session is connected. What you do here waits until one is.'
  if (say === noticeText) return
  noticeText = say
  $('notice').hidden = !say
  const button = el('button', { className: 'btn', textContent: 'Open a session' })
  button.onclick = async () => {
    try { await inProject('open_session') } catch (e) { $('notice').append(el('span', { className: 'error', textContent: String(e.message ?? e) })) }
  }
  $('notice').replaceChildren(el('span', { textContent: say }), ...(ready && !connected ? [button] : []))
}

// ---- Settings --------------------------------------------------------------

const MODELS = ['default', 'opus', 'sonnet', 'haiku', 'fable']
const EFFORTS = ['default', 'low', 'medium', 'high', 'xhigh', 'max']
const PER_AGENT = { Models: ['model', MODELS], Effort: ['effort', EFFORTS] }
const FIELDS = {
  'Settings merge': ['Merge', ['ask', 'auto'], 'ask: every PR waits for you. auto: the approver may merge jobs with nobody looking, except those that change high-risk paths.'],
  'Settings base': ['Base branch', null, 'Jobs start from it and merge into it.'],
  'Settings parallel': ['Jobs at once', ['1', '2', '3']],
  'Settings next': ['Auto start', ['ask', 'auto'], 'ask: ready tickets wait until you start them. auto: they start by themselves when a slot is free, except those of outside authors.'],
  'Settings watch': ['Watch', ['ask', 'auto'], 'auto: the factory watches every PR that waits, by itself.'],
  'Tickets source': ['Source', null, 'none, github, or the name of an MCP server such as linear.'],
  'Tickets project': ['Project', null, 'For GitHub: owner/repo, or empty for this repo.'],
  'Tickets label': ['Label', null, 'Automatic intake takes only tickets with it.'],
  'Tickets assignee': ['Assigned to', ['me', 'anyone'], 'me: automatic intake takes only tickets that are also assigned to you. anyone: every ticket with the label.'],
  'Tickets intake': ['Look every', null, 'Such as 15m, 1h or 1d, or off.'],
  'Tickets update': ['Change tickets', ['no', 'yes'], 'yes: the factory moves tickets on, and closes them.'],
}
const HEADINGS = { Settings: 'Jobs', Models: 'Model of each agent', Effort: 'Effort of each agent', Tickets: 'Tickets' }
const EFFORT_HINT = 'More effort costs more. default: what the plugin sets, if anything.'
let config = null // as it was opened

$('settings').onclick = async () => {
  $('config-error').textContent = ''
  $('config-body').replaceChildren()
  $('config-save').disabled = true
  showDialog($('config'))
  try {
    config = await inProject('settings')
    config.root = root
  } catch (e) {
    $('config-error').textContent = String(e.message ?? e)
    return
  }
  $('config-save').disabled = false
  const out = []
  let section = ''
  for (const f of config.fields) {
    if (f.section !== section) out.push(el('h3', { textContent: HEADINGS[section = f.section] }), section === 'Effort' ? el('small', { textContent: EFFORT_HINT }) : '')
    const [label, options, hint] = PER_AGENT[f.section] ? [f.key, PER_AGENT[f.section][1]] : FIELDS[`${f.section} ${f.key}`]
    const name = `${f.section} ${f.key}`
    const node = options ? el('select', { name }, ...options.map((o) => el('option', { value: o, textContent: o, selected: o === f.value }))) : el('input', { name, value: f.value, autocomplete: 'off', spellcheck: false })
    const wrong = f.ignored ? `The file says “${f.ignored}”, which isn’t valid, so “${f.value}” counts.` : hint
    if (PER_AGENT[f.section]) {
      // Each agent has a field in two sections, so its name alone doesn't tell a screen reader which one it is.
      node.setAttribute('aria-label', `${f.key} ${PER_AGENT[f.section][0]}`)
      if (wrong) node.setAttribute('aria-description', wrong)
    }
    out.push(el('label', {}, el('span', { textContent: label }), node, wrong ? el('small', { textContent: wrong }) : null))
  }
  const all = el('textarea', { className: 'code', name: 'text', value: config.text, spellcheck: false })
  out.push(el('h3', { textContent: 'The rest: checks, setup, rules and what always needs you' }), field('text', '.claude/factory.md', all, 'The fields above win over the same lines here. Commit the file afterwards, so that your team has it too.'))
  $('config-body').replaceChildren(...out)
}

$('config').querySelector('form').onsubmit = async (e) => {
  e.preventDefault()
  const form = new FormData(e.target)
  // Only what was changed, so that the file keeps its lines.
  const changes = config.fields.filter((f) => form.get(`${f.section} ${f.key}`) !== f.value).map((f) => [f.section, f.key, form.get(`${f.section} ${f.key}`)])
  const words = form.get('text').replaceAll('\r\n', '\n')
  try {
    await call('save_settings', { root: config.root, before: config.text, words, changes })
    $('config').close()
    poll()
  } catch (error) {
    $('config-error').textContent = String(error.message ?? error)
  }
}
$('config-close').onclick = () => $('config').close()

// Links open in the user's browser, never in this window.
document.addEventListener('click', (e) => {
  const a = e.target.closest('a')
  if (!a) return
  e.preventDefault()
  if (isHttps(a.href)) call('open_url', { url: a.href })
})

// ---- Job files -----------------------------------------------------------

let open = null // { id, file, text, files, facts }

/** The steps that an agent does: name, key in agents.json, agent, the file that it writes, and the round. */
const agentSteps = (job) => [
  ['Intake', 'intake', 'intake', 'intake.md'], ['Plan', 'plan', 'planner', 'spec.md'], ['Build', 'build', 'builder', 'build.md'],
  ...(job.rounds ?? []).flatMap((_, i) => REVIEWERS.map(([key, name]) =>
    [name, `round-${i + 1}/review-${key}`, `review-${key}`, `round-${i + 1}/review-${key}.md`, `Round ${i + 1}`])),
  ['Approve', 'approve', 'approver', 'decision.md'],
]

const pathsOf = (job) => [
  ['Comment', 'comment.md'], ['Pull request', 'pr.md'],
  ['Spec', 'spec.md'], ['Intake', 'intake.md'], ['Request', 'request.md'], ['Ticket', 'ticket.md'], ['Steps', 'steps'], ['Build', 'build.md'], ['Conflict', 'conflict.md'],
  ...(job.rounds ?? []).flatMap((_, i) => REVIEWERS.map(([key, name]) => [name, `round-${i + 1}/review-${key}.md`, `Round ${i + 1}`])),
  ['PR text', 'pull-request.md'], ['Decision', 'decision.md'], ['Watch', 'watch.md'], ['Feedback', 'feedback.md'], ['Agents', 'agents.json'], ['Tokens', 'tokens'], ['Log', 'log.jsonl'],
]

/** Replaces the content of a part of the panel. Focus stays on the same item, or goes to Close if that is gone. */
function replaceInPanel(parent, ...nodes) {
  const active = document.activeElement
  const key = parent.contains(active) ? active.dataset.key : null
  parent.replaceChildren(...nodes)
  if (key) ([...parent.querySelectorAll('[data-key]')].find((n) => n.dataset.key === key) ?? $('close')).focus()
}

function showFacts(job) {
  const facts = JSON.stringify([job.stage, job.watch, job.broken, job.note, job.ticket, job.pr, job.branch, job.commands, requests])
  if (facts === open.facts) return
  open.facts = facts
  replaceInPanel($('facts'), tags(job), links(job) ?? '',
    job.branch ? el('span', { className: 'mono', textContent: job.branch }) : '')
  replaceInPanel($('actions'), ...buttons(job))
}

/** One button for each file, with the reviews of a round in a group. */
function fileList(found, shown, choose) {
  const out = []
  let group = null
  for (const f of found) {
    const b = el('button', { textContent: f.name, onclick: () => choose(f.path) })
    b.dataset.key = f.path
    b.setAttribute('aria-pressed', f === shown)
    if (!f.round) { out.push(b); continue }
    if (group?.dataset.round !== f.round) {
      const id = f.round.toLowerCase().replace(' ', '-')
      group = el('div', {}, el('span', { id, textContent: f.round }))
      group.dataset.round = f.round
      group.setAttribute('role', 'group')
      group.setAttribute('aria-labelledby', id)
      out.push(group)
    }
    group.append(b)
  }
  return out
}

function openJob(id) {
  open = { id, file: null, text: null, files: '', facts: '' }
  $('job-title').textContent = jobs.find((j) => j.id === id)?.title || id
  $('facts').replaceChildren()
  $('actions').replaceChildren()
  $('files').replaceChildren()
  $('doc').replaceChildren(el('p', { textContent: 'Loading…' }))
  showDialog($('dialog'))
  loadFiles()
}

async function loadFiles() {
  const current = open
  const job = jobs.find((j) => j.id === current?.id)
  if (!job) return
  showFacts(job)
  const all = await inProject('files', { id: job.id })
  all['agents.json'] = agentsOf(job, all)
  if (all['agents.json']) all.tokens ??= '{}' // agents worked on it, but nothing is known about their tokens
  const found = pathsOf(job).filter(([, path]) => all[path] != null).map(([name, path, round]) => ({ name, path, round, text: all[path] }))
  if (open !== current) return
  if (!found.length) {
    $('doc').replaceChildren(el('p', { textContent: 'No files yet.' }))
    return
  }
  const shown = found.find((f) => f.path === current.file) ?? found[0]
  current.file = shown.path
  const key = found.map((f) => f.path).join() + shown.path
  if (key !== current.files) {
    current.files = key
    replaceInPanel($('files'), ...fileList(found, shown, (path) => { current.file = path; loadFiles() }))
  }
  const id = shown.path + '\n' + shown.text
  if (id === current.text) return
  const doc = $('doc')
  const same = current.text?.startsWith(shown.path + '\n')
  const top = doc.scrollTop
  const atEnd = doc.scrollHeight - doc.scrollTop - doc.clientHeight < 8
  if (shown.path === 'steps' && same && id.startsWith(current.text + '\n')) {
    doc.firstElementChild.append(...stepItems(id.slice(current.text.length + 1)))
  } else {
    doc.replaceChildren(...(shown.path === 'log.jsonl' ? log(shown.text) : shown.path === 'steps' ? [el('ul', { className: 'steps' }, ...stepItems(shown.text))]
      : shown.path === 'agents.json' ? agents(shown.text) : shown.path === 'tokens' ? tokens(shown.text) : markdown(shown.text)))
    if (same) doc.scrollTop = top
  }
  current.text = id
  if (shown.path === 'steps' && (!same || atEnd)) doc.scrollTop = doc.scrollHeight
  else if (!same) doc.scrollTop = 0
}

$('close').onclick = () => $('dialog').close()
$('dialog').onclick = (e) => e.target === $('dialog') && $('dialog').close()
$('dialog').onclose = () => {
  const id = open?.id
  open = null
  focusJob(id) // the browser can't, if the board was rendered again meanwhile
}

/** The builder's steps, the newest last. They aren't `time` elements, since those turn into "4 min ago". */
function stepItems(text) {
  return text.split('\n').map((line) => {
    const step = JSON.parse(line)
    const date = new Date(step.time)
    const at = date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    return el('li', {}, el('span', { className: 'at', title: date.toLocaleString(), textContent: at }), ' ', ...stepParts(step, 'done'),
      step.command ? el('code', { className: 'command', textContent: step.command }) : null)
  })
}

/** The steps that have started, as JSON, or null without any. A job of an older version has only the files of its steps. */
function agentsOf(job, all) {
  const known = JSON.parse(all['agents.json'] ?? '{}')
  const steps = agentSteps(job).filter(([, key, , file]) => known[key] || all[file] != null)
    .map(([name, key, agent, , round]) => ({ name, round, agent: known[key]?.agent ?? agent, model: known[key]?.model }))
  return steps.length ? JSON.stringify(steps) : null
}

/** One line for each step, with the reviewers of a round below it. */
function agents(text) {
  const list = el('ul')
  let group = null
  for (const { name, round, agent, model } of JSON.parse(text)) {
    const line = el('li', {}, `${name}: `, el('code', { textContent: agent }), ...(model ? [', ', el('code', { textContent: model })] : []))
    if (!round) { list.append(line); continue }
    if (group?.round !== round) {
      group = { round, ul: el('ul') }
      list.append(el('li', {}, round, group.ul))
    }
    group.ul.append(line)
  }
  return [list]
}

/** A number of tokens: short, with the full one in its tooltip. */
function amount(n) {
  if (n == null) return 'Not known'
  const short = n < 1000 ? n : n < 999500 ? `${Math.round(n / 1000)}k` : `${(n / 1e6).toFixed(1).replace('.0', '')}M`
  return el('span', { title: n.toLocaleString(), textContent: short })
}

/** One table of the tokens. Its rows are sorted already. */
function tokenTable(key, title, column, rows, note) {
  if (!rows.length) return []
  const id = `tokens-${key}`
  const head = (scope, ...content) => el('th', { scope }, ...content)
  const table = el('table', {},
    el('thead', {}, el('tr', {}, ...[column, 'Tokens', 'Cache reads'].map((name) => head('col', name)))),
    el('tbody', {}, ...rows.map(({ name, round, tokens, reads }) =>
      el('tr', {}, head('row', round ? `Round ${round}: ${name}` : name), el('td', {}, amount(tokens)), el('td', {}, amount(reads))))))
  table.setAttribute('aria-labelledby', id)
  return [el('h2', { id, textContent: title }), note ? el('p', { className: 'note', textContent: note }) : '', table]
}

/** What the job's tokens were spent on. */
function tokens(text) {
  const all = JSON.parse(text)
  if (all.tokens == null) return [el('p', { textContent: 'Not known. Claude Code’s transcripts of this job are gone or can’t be read.' })]
  return [
    el('p', {}, all.incomplete ? 'At least ' : '', amount(all.tokens), ' tokens, and ', amount(all.reads), ' cache reads.',
      all.incomplete ? ' Some transcripts are gone, so what they used is missing.' : ''),
    el('p', { className: 'note', textContent: 'Tokens are input, output and cache writes. The Claude Code session that runs the factory isn’t included.' }),
    ...tokenTable('steps', 'Steps', 'Step', all.steps),
    ...tokenTable('agents', 'Agents', 'Agent', all.agents),
    ...tokenTable('tools', 'Tools', 'Tool', all.tools, 'An estimate, since Claude Code counts tokens for each reply and not for each tool.'),
    ...tokenTable('skills', 'Skills', 'Skill', all.skills, 'The skill that Claude Code names for a reply. Often it is the command that started the agent.'),
  ]
}

/** The job's log, one line for each entry. */
function log(text) {
  return [el('ul', {}, ...text.trim().split('\n').map((line) => {
    let entry
    try { entry = JSON.parse(line) } catch { return el('li', { textContent: line }) }
    const { time, from, to, ...more } = entry
    const what = to ? `${from ? `${from} → ` : ''}${to}` : ''
    const rest = Object.entries(more).filter(([, v]) => v != null).map(([k, v]) => `${k}: ${v}`).join(', ')
    return el('li', { textContent: `${new Date(time).toLocaleString()}  ${[what, rest].filter(Boolean).join(', ')}` })
  }))]
}

// ---- Markdown: just what the job files use ---------------------------------

function inline(text) {
  return text.split(/(`[^`]+`|\*\*[^*]+\*\*|\[[^\]]+\]\(https?:\/\/[^)\s]+\))/).filter(Boolean).map((part) => {
    if (/^`.+`$/.test(part)) return el('code', { textContent: part.slice(1, -1) })
    if (/^\*\*.+\*\*$/.test(part)) return el('strong', { textContent: part.slice(2, -2) })
    const link = part.match(/^\[(.+)\]\((https?:.+)\)$/)
    return link ? el('a', { href: link[2], textContent: link[1] }) : part
  })
}

function markdown(source) {
  const out = []
  const lists = [] // open lists, by indent
  let para = null
  let code = null
  for (const line of source.split('\n')) {
    if (/^\s*```/.test(line)) {
      if (code) code = null
      else out.push(el('pre', {}, (code = el('code'))))
      para = null
      lists.length = 0
      continue
    }
    if (code) { code.append(line + '\n'); continue }
    let m
    if (!line.trim()) { para = null; continue }
    if ((m = line.match(/^(VERDICT: )?(PASS|CHANGES|APPROVE|ESCALATE|READY|NEEDS INPUT)\s*$/))) {
      out.push(el('p', { className: `verdict ${/PASS|APPROVE|READY/.test(m[2]) ? 'good' : 'bad'}`, textContent: line }))
      para = null
    } else if ((m = line.match(/^(#{1,6}) (.*)/))) {
      out.push(el(`h${Math.min(m[1].length, 3)}`, {}, ...inline(m[2])))
      para = null
      lists.length = 0
    } else if ((m = line.match(/^(\s*)(?:[-*]|(\d+)[.)]) (.*)/))) {
      const indent = m[1].length
      while (lists.length && lists.at(-1).indent > indent) lists.pop()
      if (!lists.length || lists.at(-1).indent < indent) {
        const ul = el('ul')
        const parent = lists.at(-1)?.ul.lastElementChild
        parent ? parent.append(ul) : out.push(ul)
        lists.push({ indent, ul })
      }
      const text = m[3].replace(/^\[ \] /, '☐ ').replace(/^\[x\] /i, '☑ ')
      para = el('li', {}, ...inline(text))
      if (m[2]) para.style.listStyleType = `"${m[2]}. "`
      lists.at(-1).ul.append(para)
    } else if (para) {
      para.append(' ', ...inline(line.trim())) // a wrapped line
    } else {
      para = el('p', {}, ...inline(line))
      out.push(para)
      lists.length = 0
    }
  }
  return out
}

poll()
setInterval(poll, 3000)
