#!/usr/bin/env python3
"""Adds the tokens and time of a factory agent that has finished to its job's usage.json.

Usage: usage.py JOB AGENT AGENT_ID [DURATION_MS]

The tokens come from Claude Code's own log of the agent. That log holds private
conversations: only numbers may leave it. Its format is not documented, so expect any field to be missing.
"""
import fcntl
import glob
import json
import os
import re
import sys

AGENTS = ('intake', 'planner', 'builder', 'review-ui-ux', 'review-security', 'review-code', 'approver')


def number(value):
    return value if type(value) is int else 0


def parse(text):
    """The JSON object in a text, or an empty one if it has none."""
    try:
        value = json.loads(text)
    except ValueError:
        return {}
    return value if isinstance(value, dict) else {}


def read_log(agent_id):
    """The tokens and cache reads of all runs of an agent, or None if there are none."""
    config = os.environ.get('CLAUDE_CONFIG_DIR') or os.path.expanduser('~/.claude')
    usages = {}  # by message: one message can be on several lines, and its last usage counts
    for path in glob.glob(os.path.join(glob.escape(config), 'projects/*/*/subagents', f'agent-{agent_id}.jsonl')):
        with open(path, encoding='utf-8', errors='replace') as log:
            for line in log:
                message = parse(line).get('message')
                if isinstance(message, dict) and isinstance(message.get('usage'), dict):
                    usages[str(message.get('id') or f'line {len(usages)}')] = message['usage']
    if not usages:
        return None

    def total(*fields):
        return sum(number(usage.get(field)) for usage in usages.values() for field in fields)

    return total('input_tokens', 'output_tokens', 'cache_creation_input_tokens'), total('cache_read_input_tokens')


def main(args):
    if len(args) not in (3, 4):
        sys.exit('Usage: usage.py JOB AGENT AGENT_ID [DURATION_MS]')
    job, agent, agent_id = args[:3]
    duration = args[3] if len(args) == 4 else '0'
    if not os.path.isdir(job):
        sys.exit('JOB is not a folder.')
    if agent not in AGENTS:
        sys.exit(f'AGENT must be one of: {", ".join(AGENTS)}.')
    if not re.fullmatch(r'[A-Za-z0-9_-]+', agent_id):
        sys.exit('AGENT_ID may only have letters, digits, - and _.')
    if not re.fullmatch(r'[0-9]{1,15}', duration):
        sys.exit('DURATION_MS must be a whole number.')

    found = read_log(agent_id)
    if not found:
        print(f'No usage found for {agent}.')
        return
    tokens, cached = found

    with open(os.path.join(job, 'usage.json'), 'a+', encoding='utf-8', errors='replace') as file:
        fcntl.flock(file, fcntl.LOCK_EX)  # until the file is closed: reviewers can finish together
        file.seek(0)
        usage = parse(file.read())
        old = usage.get(agent_id)
        if not isinstance(old, dict):
            old = {}
        if (old.get('tokens'), old.get('cached')) == (tokens, cached):
            print(f'{agent}: already counted.')
            return
        usage[agent_id] = {
            'agent': agent,
            'runs': number(old.get('runs')) + 1,
            'tokens': tokens,  # the log has all runs, but the duration is for one
            'cached': cached,
            'ms': number(old.get('ms')) + int(duration),
        }
        file.truncate(0)
        file.write(json.dumps(usage, indent=2) + '\n')
    print(f'{agent}: {tokens} tokens, {cached} cache reads.')


main(sys.argv[1:])
