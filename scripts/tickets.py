#!/usr/bin/env python3
"""Reads and updates tickets in the tool that `## Tickets` in .claude/factory.md names.

  tickets.py list [n]            the next n open tickets that have no job yet
  tickets.py get <ref> [job-id]  one ticket; with a job id, also writes its ticket.md
  tickets.py start <ref>         work started
  tickets.py pr <ref> <url>      a pull request is open
  tickets.py done <ref>          the job merged

start, pr and done change nothing unless the settings say `update: yes`.
Tickets are printed as one JSON object per line. Needs only Python's standard library, and `gh` for GitHub.
"""
import base64
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

SOURCES = ('backlog', 'github', 'linear', 'jira', 'mcp')
INSIDERS = ('OWNER', 'MEMBER', 'COLLABORATOR')
KEY = r'[A-Za-z][A-Za-z0-9_]*-\d+'


class Problem(Exception):
    """Something the user can act on. Shown without a traceback."""


# ---- Settings ----------------------------------------------------------------

def run(*command, stdin=None):
    try:
        done = subprocess.run(command, input=stdin, capture_output=True, text=True)
    except FileNotFoundError:
        raise Problem(f'{command[0]} is not installed.')
    if done.returncode:
        raise Problem(f'{command[0]} failed: {done.stderr.strip() or done.stdout.strip()}')
    return done.stdout


def find_root():
    """The main checkout, even from a worktree."""
    return run('git', 'worktree', 'list', '--porcelain').split('\n', 1)[0][len('worktree '):]


def read_settings(text):
    """The `- key: value` lines under `## Tickets`. Without that section, jobs come from the backlog."""
    text = re.sub(r'<!--.*?-->', '', text, flags=re.S)
    section = re.search(r'^## Tickets[ \t]*$(.*?)(?=^## |\Z)', text, flags=re.S | re.M)
    found = dict(re.findall(r'^[-*] *([a-z]+):[ \t]*(.*?)[ \t]*$', section.group(1), flags=re.M)) if section else {}
    settings = {key: found.get(key, '').strip('`') for key in ('source', 'project', 'site', 'label', 'update')}
    settings['source'] = settings['source'].lower() or 'backlog'
    settings['label'] = settings['label'] or 'factory'
    if settings['label'].lower() == 'none':
        settings['label'] = None
    settings['update'] = settings['update'].lower() == 'yes'
    if settings['source'] not in SOURCES:
        raise Problem(f"Unknown ticket source `{settings['source']}`. Use one of: {', '.join(SOURCES)}.")
    return settings


def secret(name):
    value = os.environ.get(name, '').strip()
    if not value:
        raise Problem(f'{name} is not set. Set it in your environment, never in .claude/factory.md.')
    return value


# ---- HTTP --------------------------------------------------------------------

class NoRedirects(urllib.request.HTTPRedirectHandler):
    """A redirect would send the credentials on to another address."""

    def redirect_request(self, *args):
        return None


def http(url, auth, body=None):
    request = urllib.request.Request(url, data=None if body is None else json.dumps(body).encode())
    request.add_header('Authorization', auth)
    request.add_header('Accept', 'application/json')
    request.add_header('Content-Type', 'application/json')
    host = urllib.parse.urlsplit(url).hostname
    try:
        with urllib.request.build_opener(NoRedirects).open(request, timeout=30) as response:
            text = response.read().decode()
    except urllib.error.HTTPError as e:
        detail = e.read().decode(errors='replace')[:500]
        hint = ' Check your credentials.' if e.code in (401, 403) else ''
        raise Problem(f'{host} answered {e.code}.{hint} {detail}'.strip())
    except (urllib.error.URLError, OSError) as e:
        raise Problem(f"Can't reach {host}: {getattr(e, 'reason', e)}")
    return json.loads(text) if text.strip() else {}


# ---- Sources -----------------------------------------------------------------
# Each has: find(ref) -> id, list() -> tickets in the order to take them, get(id), start(id), pr(id, url), done(id).
# The last three return what they did, in a few words.

class GitHub:
    def __init__(self, settings):
        self.label = settings['label']
        self.repo = settings['project']
        if not self.repo:
            match = re.search(r'github\.com[:/]([^/]+/[^/]+?)(?:\.git)?/?$', run('git', 'remote', 'get-url', 'origin').strip())
            self.repo = match.group(1) if match else ''
        if not re.fullmatch(r'[\w.-]+/[\w.-]+', self.repo):
            raise Problem('For GitHub Issues, set `project` to owner/repo.')

    def api(self, path):
        return json.loads(run('gh', 'api', f'repos/{self.repo}/{path}'))

    def find(self, ref):
        match = re.fullmatch(r'(?:https://github\.com/([\w.-]+/[\w.-]+)/issues/|([\w.-]+/[\w.-]+)?#?)(\d+)(?:[?#].*)?', ref)
        if not match:
            raise Problem(f'`{ref}` is not a GitHub issue. Use #12 or its link.')
        repo = match.group(1) or match.group(2) or self.repo
        if repo.lower() != self.repo.lower():
            raise Problem(f'`{ref}` is not in {self.repo}, the project in the settings.')
        return f'{self.repo}#{match.group(3)}'

    def ticket(self, issue):
        return {
            'id': f"{self.repo}#{issue['number']}", 'title': issue['title'], 'url': issue['html_url'],
            'text': issue.get('body') or '', 'outside': issue.get('author_association') not in INSIDERS,
        }

    def list(self):
        query = {'state': 'open', 'sort': 'created', 'direction': 'asc', 'per_page': 100}
        if self.label:
            query['labels'] = self.label
        page = 1
        while True:
            issues = self.api('issues?' + urllib.parse.urlencode(dict(query, page=page)))
            yield from (self.ticket(i) for i in issues if 'pull_request' not in i) # this API returns both
            if len(issues) < 100:
                return
            page += 1

    def get(self, id):
        issue = self.api('issues/' + id.split('#')[1])
        if 'pull_request' in issue:
            raise Problem(f'{id} is a pull request, not an issue.')
        return self.ticket(issue)

    def start(self, id):
        return 'GitHub issues have no "in progress" state, nothing to change'

    def pr(self, id, url):
        return 'GitHub links the pull request by itself, nothing to change'

    def done(self, id):
        number = id.split('#')[1]
        if self.api('issues/' + number)['state'] == 'closed':
            return 'already closed'
        run('gh', 'issue', 'close', number, '--repo', self.repo)
        return 'closed'


class Linear:
    FIELDS = 'identifier title url description priority createdAt'
    ORDER = ['triage', 'backlog', 'unstarted', 'started', 'completed']

    def __init__(self, settings):
        self.team = settings['project']
        self.label = settings['label']
        self.key = secret('LINEAR_API_KEY')

    def api(self, query, **variables):
        answer = http('https://api.linear.app/graphql', self.key, {'query': query, 'variables': variables})
        if answer.get('errors'):
            raise Problem('Linear: ' + '; '.join(e.get('message', '?') for e in answer['errors']))
        return answer['data']

    def find(self, ref):
        match = re.fullmatch(rf'(?:https://linear\.app/[^/]+/issue/)?({KEY})(?:[/?#].*)?', ref)
        if not match:
            raise Problem(f'`{ref}` is not a Linear issue. Use ENG-12 or its link.')
        return match.group(1).upper()

    def ticket(self, issue):
        return {'id': issue['identifier'], 'title': issue['title'], 'url': issue['url'],
                'text': issue.get('description') or '', 'outside': False}

    def list(self):
        if not self.team:
            raise Problem('For Linear, set `project` to the team key, such as ENG.')
        where = {'team': {'key': {'eq': self.team.upper()}}, 'state': {'type': {'in': ['backlog', 'unstarted']}}}
        if self.label:
            where['labels'] = {'some': {'name': {'eqIgnoreCase': self.label}}}
        issues, after = [], None
        while True:
            page = self.api('query($where: IssueFilter, $after: String) { issues(filter: $where, first: 100, after: $after) '
                            '{ nodes { %s } pageInfo { hasNextPage endCursor } } }' % self.FIELDS, where=where, after=after)['issues']
            issues += page['nodes']
            if not page['pageInfo']['hasNextPage']:
                break
            after = page['pageInfo']['endCursor']
        # 1 is urgent and 4 is low, but 0 means that no priority is set
        return [self.ticket(i) for i in sorted(issues, key=lambda i: (i['priority'] or 9, i['createdAt']))]

    def get(self, id):
        return self.ticket(self.api('query($id: String!) { issue(id: $id) { %s } }' % self.FIELDS, id=id)['issue'])

    def move(self, id, kind):
        issue = self.api('query($id: String!) { issue(id: $id) { id state { name type } '
                         'team { states(first: 100) { nodes { id name type position } } } } }', id=id)['issue']
        now = issue['state']
        if now['type'] not in self.ORDER or self.ORDER.index(now['type']) >= self.ORDER.index(kind):
            return f"left in {now['name']}"
        states = [s for s in issue['team']['states']['nodes'] if s['type'] == kind]
        if not states:
            raise Problem(f'The team of {id} has no {kind} status.')
        to = min(states, key=lambda s: s['position'])
        self.api('mutation($id: String!, $state: String!) { issueUpdate(id: $id, input: { stateId: $state }) { success } }',
                 id=issue['id'], state=to['id'])
        return f"moved to {to['name']}"

    def start(self, id):
        return self.move(id, 'started')

    def pr(self, id, url):
        self.api('mutation($id: String!, $body: String!) { commentCreate(input: { issueId: $id, body: $body }) { success } }',
                 id=id, body=f'Pull request: {url}')
        return 'commented with the pull request'

    def done(self, id):
        return self.move(id, 'completed')


class Jira:
    ORDER = ['new', 'indeterminate', 'done']
    NAMES = {'indeterminate': ['in progress', 'in development', 'doing'], 'done': ['done', 'closed', 'resolved', 'completed', 'complete']}

    def __init__(self, settings):
        self.project = settings['project']
        self.label = settings['label']
        # The settings file is in git. Only Atlassian's own addresses may ever get the token.
        match = re.fullmatch(r'(?:https://)?([a-z0-9][a-z0-9-]*\.atlassian\.net)/?', settings['site'].lower())
        if not match:
            raise Problem('For Jira, set `site` to your Jira Cloud address, such as https://example.atlassian.net.')
        self.site = 'https://' + match.group(1)
        login = secret('JIRA_EMAIL') + ':' + secret('JIRA_API_TOKEN')
        self.auth = 'Basic ' + base64.b64encode(login.encode()).decode()

    def api(self, path, body=None):
        return http(f'{self.site}/rest/api/2/{path}', self.auth, body) # version 2 has plain text where 3 has JSON documents

    def find(self, ref):
        match = re.fullmatch(rf'(?:(https://[^/]+)/browse/)?({KEY})(?:[/?#].*)?', ref)
        if not match:
            raise Problem(f'`{ref}` is not a Jira issue. Use APP-12 or its link.')
        if match.group(1) and match.group(1).lower() != self.site:
            raise Problem(f'`{ref}` is not on {self.site}, the site in the settings.')
        return match.group(2).upper()

    def ticket(self, issue):
        fields = issue['fields']
        return {'id': issue['key'], 'title': fields['summary'], 'url': f"{self.site}/browse/{issue['key']}",
                'text': fields.get('description') or '', 'outside': False}

    def list(self):
        if not re.fullmatch(r'[A-Za-z][A-Za-z0-9_]*', self.project):
            raise Problem('For Jira, set `project` to the project key, such as APP.')
        jql = f'project = "{self.project}" AND statusCategory = "To Do"'
        if self.label:
            jql += ' AND labels = "%s"' % self.label.replace('\\', '\\\\').replace('"', '\\"')
        query = {'jql': jql + ' ORDER BY priority DESC, created ASC', 'fields': 'summary,description', 'maxResults': 100}
        while True:
            page = self.api('search/jql?' + urllib.parse.urlencode(query))
            yield from map(self.ticket, page.get('issues', []))
            if not page.get('nextPageToken'):
                return
            query['nextPageToken'] = page['nextPageToken']

    def get(self, id):
        return self.ticket(self.api(f'issue/{id}?fields=summary,description'))

    def move(self, id, kind):
        now = self.api(f'issue/{id}?fields=status')['fields']['status']
        category = now['statusCategory']['key']
        if category not in self.ORDER or self.ORDER.index(category) >= self.ORDER.index(kind):
            return f"left in {now['name']}"
        options = [t for t in self.api(f'issue/{id}/transitions')['transitions'] if t['to']['statusCategory']['key'] == kind]
        named = {t['to']['name'].lower(): t for t in reversed(options)}
        to = next((named[name] for name in self.NAMES[kind] if name in named), None)
        # "Won't do" also counts as done for Jira, so never guess that one
        if not to and kind != 'done' and len(options) == 1:
            to = options[0]
        if not to:
            names = ', '.join(t['to']['name'] for t in options) or 'none'
            raise Problem(f"Can't tell which status to move {id} to (possible: {names}). Move it by hand.")
        self.api(f'issue/{id}/transitions', {'transition': {'id': to['id']}})
        return f"moved to {to['to']['name']}"

    def start(self, id):
        return self.move(id, 'indeterminate')

    def pr(self, id, url):
        self.api(f'issue/{id}/comment', {'body': f'Pull request: {url}'})
        return 'commented with the pull request'

    def done(self, id):
        return self.move(id, 'done')


# ---- Commands ----------------------------------------------------------------

def taken(root):
    """Ids of the tickets that already have a job, whatever its stage."""
    try:
        with open(os.path.join(root, '.factory/board.json'), encoding='utf-8') as f:
            jobs = json.load(f).get('jobs', [])
    except FileNotFoundError:
        return set()
    except ValueError:
        raise Problem(".factory/board.json isn't valid JSON, so I can't tell which tickets have a job.")
    return {job['ticket']['id'].lower() for job in jobs if job.get('ticket')}


def show(ticket):
    print(json.dumps({key: ticket[key] for key in ('id', 'title', 'url')}, ensure_ascii=False))


def write_ticket(root, job, ticket):
    if not re.fullmatch(r'[a-z0-9][a-z0-9-]*', job):
        raise Problem(f'`{job}` is not a job id.')
    folder = os.path.join(root, '.factory/jobs', job)
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, 'ticket.md'), 'w', encoding='utf-8') as f:
        f.write(f"# {ticket['title']}\n\n- Ticket: {ticket['id']}\n- Link: {ticket['url']}\n"
                f"- Outside author: {'yes' if ticket['outside'] else 'no'}\n\n"
                f"## Description\n\n{ticket['text'].strip() or 'None.'}\n")


def main(args):
    counts = {'list': (0, 1), 'get': (1, 2), 'start': (1, 1), 'pr': (2, 2), 'done': (1, 1)}
    command, rest = (args[0], args[1:]) if args else ('', [])
    if command not in counts or not counts[command][0] <= len(rest) <= counts[command][1]:
        raise Problem(__doc__.strip())
    root = find_root()
    try:
        with open(os.path.join(root, '.claude/factory.md'), encoding='utf-8') as f:
            settings = read_settings(f.read())
    except FileNotFoundError:
        raise Problem('.claude/factory.md is missing. Run /factory:init first.')
    if settings['source'] in ('backlog', 'mcp'):
        raise Problem(f"The ticket source is `{settings['source']}`, which this script doesn't handle.")

    if command in ('start', 'pr', 'done') and not settings['update']:
        print('Nothing changed: `update` is not `yes` in the settings.')
        return
    source = {'github': GitHub, 'linear': Linear, 'jira': Jira}[settings['source']](settings)

    if command == 'list':
        if rest and not re.fullmatch(r'[1-9]\d*', rest[0]):
            raise Problem(f'`{rest[0]}` is not a number of tickets.')
        left = int(rest[0]) if rest else 1
        skip = taken(root)
        for ticket in source.list():
            if ticket['id'].lower() in skip:
                continue
            show(ticket)
            left -= 1
            if not left:
                break
        return

    id = source.find(rest[0])
    if command == 'get':
        ticket = source.get(id)
        if len(rest) > 1:
            write_ticket(root, rest[1], ticket)
        show(ticket)
    elif command == 'pr':
        if not re.fullmatch(r'https://\S+', rest[1]):
            raise Problem(f'`{rest[1]}` is not a link.')
        print(f'{id}: {source.pr(id, rest[1])}')
    else:
        print(f'{id}: {getattr(source, command)(id)}')


if __name__ == '__main__':
    try:
        main(sys.argv[1:])
    except Problem as problem:
        print(problem, file=sys.stderr)
        sys.exit(1)
