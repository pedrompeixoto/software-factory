"""Run with: python3 -m unittest discover tests. Nothing here touches the network."""
import contextlib
import io
import json
import os
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', 'scripts'))
import tickets  # noqa: E402

ENV = {'LINEAR_API_KEY': 'k', 'JIRA_EMAIL': 'a@example.com', 'JIRA_API_TOKEN': 't'}


def config(**keys):
    return '## Settings\n\n- merge: ask\n\n## Tickets\n\n' + ''.join(f'- {k}: {v}\n' for k, v in keys.items()) + '\n## Project\n\n- source: no\n'


def settings(**keys):
    return tickets.read_settings(config(**keys))


class Settings(unittest.TestCase):
    def test_no_section_means_backlog(self):
        self.assertEqual(tickets.read_settings('## Settings\n\n- merge: ask\n')['source'], 'backlog')

    def test_reads_only_its_section_and_no_comments(self):
        s = tickets.read_settings('## Tickets\n\n- source: github\n<!--\n- source: jira\n-->\n- project:\n- label: none\n- update: yes\n\n## Project\n\n- source: no\n')
        self.assertEqual(s, {'source': 'github', 'project': '', 'site': '', 'label': None, 'update': True})

    def test_the_template_is_valid(self):
        with open(os.path.join(os.path.dirname(__file__), '..', 'reference', 'config-template.md')) as f:
            s = tickets.read_settings(f.read())
        self.assertEqual((s['source'], s['label'], s['update']), ('backlog', 'factory', False))

    def test_unknown_source(self):
        with self.assertRaises(tickets.Problem):
            settings(source='trello')


@mock.patch.dict(os.environ, ENV)
class Refs(unittest.TestCase):
    def test_github(self):
        g = tickets.GitHub(settings(source='github', project='o/r'))
        for ref in ('#12', '12', 'o/r#12', 'https://github.com/o/r/issues/12', 'https://github.com/o/r/issues/12#issuecomment-1'):
            self.assertEqual(g.find(ref), 'o/r#12')
        for ref in ('x/y#12', 'https://github.com/x/y/issues/12', 'https://github.com/o/r/pull/12', 'ENG-1'):
            with self.assertRaises(tickets.Problem):
                g.find(ref)

    def test_linear(self):
        source = tickets.Linear(settings(source='linear', project='ENG'))
        for ref in ('ENG-12', 'eng-12', 'https://linear.app/acme/issue/ENG-12/some-title'):
            self.assertEqual(source.find(ref), 'ENG-12')

    def test_jira(self):
        j = tickets.Jira(settings(source='jira', project='APP', site='https://acme.atlassian.net/'))
        self.assertEqual(j.find('https://acme.atlassian.net/browse/APP-3'), 'APP-3')
        with self.assertRaises(tickets.Problem):
            j.find('https://other.atlassian.net/browse/APP-3')

    def test_jira_token_only_goes_to_atlassian(self):
        for site in ('https://evil.example', 'https://evil.example/.atlassian.net', 'https://a.atlassian.net.evil.example', 'http://a.atlassian.net', 'https://a@evil.example#.atlassian.net', ''):
            with self.assertRaises(tickets.Problem):
                tickets.Jira(settings(source='jira', project='APP', site=site))


@mock.patch.dict(os.environ, ENV)
class Lists(unittest.TestCase):
    def test_github_skips_pull_requests_and_marks_outsiders(self):
        issue = {'number': 1, 'title': 'A', 'html_url': 'u', 'body': None, 'author_association': 'NONE'}
        with mock.patch.object(tickets, 'run', return_value=json.dumps([dict(issue, number=2, pull_request={}), issue])) as run:
            found = list(tickets.GitHub(settings(source='github', project='o/r')).list())
        self.assertEqual([(t['id'], t['outside']) for t in found], [('o/r#1', True)])
        self.assertIn('labels=factory', run.call_args[0][2])

    def test_linear_puts_no_priority_last(self):
        nodes = [{'identifier': f'E-{n}', 'title': '', 'url': '', 'priority': p, 'createdAt': str(n)} for n, p in enumerate([0, 3, 1, 3])]
        page = {'data': {'issues': {'nodes': nodes, 'pageInfo': {'hasNextPage': False, 'endCursor': None}}}}
        with mock.patch.object(tickets, 'http', return_value=page):
            found = tickets.Linear(settings(source='linear', project='E')).list()
        self.assertEqual([t['id'] for t in found], ['E-2', 'E-1', 'E-3', 'E-0'])

    def test_jira_pages_and_quotes_the_label(self):
        issue = {'key': 'APP-1', 'fields': {'summary': 'A', 'description': None}}
        pages = [{'issues': [issue], 'nextPageToken': 'x'}, {'issues': [dict(issue, key='APP-2')]}]
        with mock.patch.object(tickets, 'http', side_effect=pages) as http:
            found = list(tickets.Jira(settings(source='jira', project='APP', site='acme.atlassian.net', label='a" OR 1')).list())
        self.assertEqual([t['id'] for t in found], ['APP-1', 'APP-2'])
        self.assertIn('labels+%3D+%22a%5C%22+OR+1%22', http.call_args_list[0][0][0])
        self.assertIn('nextPageToken=x', http.call_args_list[1][0][0])


@mock.patch.dict(os.environ, ENV)
class Moves(unittest.TestCase):
    def jira(self, now, options, kind):
        status = {'fields': {'status': {'name': 'Now', 'statusCategory': {'key': now}}}}
        transitions = {'transitions': [{'id': str(i), 'to': {'name': n, 'statusCategory': {'key': c}}} for i, (n, c) in enumerate(options)]}
        with mock.patch.object(tickets, 'http', side_effect=[status, transitions, {}]) as http:
            said = getattr(tickets.Jira(settings(source='jira', site='acme.atlassian.net')), kind)('APP-1')
        return said, http.call_args_list[-1][0]

    def test_jira_picks_the_named_status(self):
        said, call = self.jira('new', [("Won't do", 'done'), ('In Review', 'indeterminate'), ('Done', 'done')], 'done')
        self.assertEqual(said, 'moved to Done')
        self.assertEqual(call[2], {'transition': {'id': '2'}})

    def test_jira_never_guesses_done(self):
        with self.assertRaises(tickets.Problem):
            self.jira('new', [("Won't do", 'done')], 'done')

    def test_jira_never_moves_back(self):
        self.assertEqual(self.jira('done', [], 'start')[0], 'left in Now')

    def linear(self, now, kind):
        states = [{'id': 'b', 'name': 'In Review', 'type': 'started', 'position': 2}, {'id': 'a', 'name': 'In Progress', 'type': 'started', 'position': 1}]
        issue = {'data': {'issue': {'id': 'uuid', 'state': {'name': 'Now', 'type': now}, 'team': {'states': {'nodes': states}}}}}
        with mock.patch.object(tickets, 'http', side_effect=[issue, {'data': {}}]):
            return getattr(tickets.Linear(settings(source='linear')), kind)('ENG-1')

    def test_linear(self):
        self.assertEqual(self.linear('backlog', 'start'), 'moved to In Progress')
        self.assertEqual(self.linear('canceled', 'start'), 'left in Now')


class Commands(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        os.makedirs(os.path.join(self.root, '.claude'))
        os.makedirs(os.path.join(self.root, '.factory'))
        self.write('.factory/board.json', json.dumps({'jobs': [{'id': 'a', 'ticket': {'id': 'O/R#1'}}, {'id': 'b'}, {'id': 'c', 'ticket': None}]}))

    def write(self, path, text):
        with open(os.path.join(self.root, path), 'w') as f:
            f.write(text)

    def main(self, *args, run=None):
        out = io.StringIO()
        with mock.patch.object(tickets, 'find_root', return_value=self.root), \
                mock.patch.object(tickets, 'run', side_effect=run or AssertionError('nothing should run')), \
                contextlib.redirect_stdout(out):
            tickets.main(list(args))
        return out.getvalue()

    def test_list_skips_tickets_with_a_job(self):
        self.write('.claude/factory.md', config(source='github', project='o/r'))
        issues = [{'number': n, 'title': f'T{n}', 'html_url': 'u', 'body': ''} for n in (1, 2, 3)]
        out = self.main('list', run=lambda *a: json.dumps(issues))
        self.assertEqual(json.loads(out), {'id': 'o/r#2', 'title': 'T2', 'url': 'u'})

    def test_get_writes_the_ticket(self):
        self.write('.claude/factory.md', config(source='github', project='o/r'))
        issue = {'number': 2, 'title': 'T', 'html_url': 'u', 'body': 'Do it', 'author_association': 'NONE'}
        self.main('get', '#2', 'my-job', run=lambda *a: json.dumps(issue))
        with open(os.path.join(self.root, '.factory/jobs/my-job/ticket.md')) as f:
            text = f.read()
        self.assertIn('- Outside author: yes', text)
        self.assertIn('Do it', text)
        with self.assertRaises(tickets.Problem):
            self.main('get', '#2', '../../x', run=lambda *a: json.dumps(issue))

    def test_updates_are_off_by_default(self):
        self.write('.claude/factory.md', config(source='github', project='o/r'))
        for args in (('start', '#2'), ('pr', '#2', 'https://x'), ('done', '#2')):
            self.assertIn('Nothing changed', self.main(*args))

    def test_done_closes_the_issue(self):
        self.write('.claude/factory.md', config(source='github', project='o/r', update='yes'))
        ran = []
        self.main('done', '#2', run=lambda *a: ran.append(a) or '{"state": "open"}')
        self.assertEqual(ran[-1], ('gh', 'issue', 'close', '2', '--repo', 'o/r'))


if __name__ == '__main__':
    unittest.main()
