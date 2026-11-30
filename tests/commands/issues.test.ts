import { describe, it, expect, vi, beforeEach } from 'vitest';
import { writeFile, unlink } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Command } from 'commander';

vi.mock('../../src/client.js', () => ({
  ytGet: vi.fn(),
  ytPost: vi.fn(),
  YtError: class YtError extends Error {
    statusCode: number;
    constructor(statusCode: number, message: string) {
      super(message);
      this.statusCode = statusCode;
      this.name = 'YtError';
    }
  },
}));

const toonInstances: Array<{
  scalar: ReturnType<typeof vi.fn>;
  blank: ReturnType<typeof vi.fn>;
  array: ReturnType<typeof vi.fn>;
  help: ReturnType<typeof vi.fn>;
  print: ReturnType<typeof vi.fn>;
}> = [];

vi.mock('../../src/toon.js', () => ({
  Toon: vi.fn().mockImplementation(() => {
    const inst = {
      scalar: vi.fn().mockReturnThis(),
      blank: vi.fn().mockReturnThis(),
      array: vi.fn().mockReturnThis(),
      help: vi.fn().mockReturnThis(),
      print: vi.fn(),
    };
    toonInstances.push(inst);
    return inst;
  }),
  toonEmpty: vi.fn(),
  toonUsageError: vi.fn((msg: string) => { throw new Error(msg); }),
  toonError: vi.fn((msg: string) => { throw new Error(msg); }),
}));

import { ytGet, ytPost } from '../../src/client.js';
import {
  getIssue,
  searchIssues,
  createIssue,
  updateIssue,
  addComment,
  executeCommand,
  registerIssueCommands,
} from '../../src/commands/issues.js';
import type { Config } from '../../src/config.js';

const mockYtGet = vi.mocked(ytGet);
const mockYtPost = vi.mocked(ytPost);
const config: Config = { url: 'https://yt.example.com', token: 'perm:abc', defaultProject: 'TW' };

const mockIssue = {
  id: '95-357390',
  idReadable: 'TW-101',
  summary: 'Fix auth timeout',
  description: 'A'.repeat(1000),
  created: 1700000000000,
  updated: 1700100000000,
  resolved: null,
  customFields: [
    { name: 'Type', value: { name: 'Bug' } },
    { name: 'State', value: { name: 'In Progress' } },
    { name: 'Priority', value: { name: 'Major' } },
    { name: 'Assignee', value: [{ login: 'alice', fullName: 'Alice Smith' }, { login: 'bob', fullName: 'Bob Jones' }] },
    { name: 'Sprint', value: [{ name: 'Sprint 2026-10' }] },
    { name: 'Swimlane', value: { name: 'Platform' } },
    { name: 'Source', value: { name: 'Customer' } },
  ],
  tags: [{ name: 'backend' }, { name: 'urgent' }],
  links: [
    {
      direction: 'INWARD',
      linkType: { name: 'Subtask', sourceToTarget: 'parent for', targetToSource: 'subtask of' },
      issues: [{ id: '95-1', idReadable: 'TW-1', summary: 'Auth Epic' }],
    },
  ],
  comments: { $count: 4 },
};

describe('getIssue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    toonInstances.length = 0;
  });

  it('fetches issue with idReadable, tags, links, and renders multi-value fields and URL', async () => {
    mockYtGet.mockResolvedValue(mockIssue);
    await getIssue(config, 'TW-101', { full: false, raw: false });

    expect(mockYtGet).toHaveBeenCalledWith(config, '/issues/TW-101', expect.stringContaining('idReadable'));
    const inst = toonInstances[0]!;
    expect(inst.scalar).toHaveBeenCalledWith('id', 'TW-101');
    expect(inst.scalar).toHaveBeenCalledWith('url', 'https://yt.example.com/issue/TW-101');
    expect(inst.scalar).toHaveBeenCalledWith('assignee', 'alice, bob');
    expect(inst.scalar).toHaveBeenCalledWith('sprint', 'Sprint 2026-10');
    expect(inst.scalar).toHaveBeenCalledWith('swimlane', 'Platform');
    expect(inst.scalar).toHaveBeenCalledWith('tags', 'backend, urgent');
    expect(inst.array).toHaveBeenCalledWith(
      'links',
      ['relation', 'id', 'summary'],
      [{ relation: 'subtask of', id: 'TW-1', summary: 'Auth Epic' }],
      { total: 1 }
    );
  });

  it('includes extra custom fields when --all-fields is set', async () => {
    mockYtGet.mockResolvedValue(mockIssue);
    await getIssue(config, 'TW-101', { allFields: true });
    const inst = toonInstances[0]!;
    expect(inst.scalar).toHaveBeenCalledWith('Source', 'Customer');
  });

  it('fetches and prints comments when --comments is set', async () => {
    mockYtGet.mockResolvedValue({
      ...mockIssue,
      comments: [
        { id: 'c1', text: 'Looks good', created: 1700000000000, author: { login: 'alice' } },
      ],
    });
    await getIssue(config, 'TW-101', { comments: true });
    expect(mockYtGet).toHaveBeenCalledWith(
      config,
      '/issues/TW-101',
      expect.stringContaining('comments(id,text,created,author(login,fullName))')
    );
    const inst = toonInstances[0]!;
    expect(inst.array).toHaveBeenCalledWith(
      'comments',
      ['author', 'created', 'text'],
      [expect.objectContaining({ author: 'alice', text: 'Looks good' })]
    );
  });

  it('prints raw JSON when --raw or --json flag set', async () => {
    mockYtGet.mockResolvedValue(mockIssue);
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    await getIssue(config, 'TW-101', { full: false, raw: true });
    expect(logSpy).toHaveBeenCalledWith(JSON.stringify(mockIssue, null, 2));

    logSpy.mockClear();
    await getIssue(config, 'TW-101', { json: true });
    expect(logSpy).toHaveBeenCalledWith(JSON.stringify(mockIssue, null, 2));
    logSpy.mockRestore();
  });

  it('calls toonError on 404', async () => {
    const { YtError } = await import('../../src/client.js');
    mockYtGet.mockRejectedValue(new YtError(404, 'not found'));
    const { toonError } = await import('../../src/toon.js');
    await expect(getIssue(config, 'TW-999', { full: false, raw: false })).rejects.toThrow();
    expect(vi.mocked(toonError)).toHaveBeenCalledWith(expect.stringContaining('TW-999'));
  });
});

describe('searchIssues', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    toonInstances.length = 0;
  });

  it('fetches with id,idReadable,summary and limit 100 by default', async () => {
    mockYtGet.mockResolvedValue([]);
    await searchIssues(config, 'auth', { detailed: false });
    expect(mockYtGet).toHaveBeenCalledWith(
      config, '/issues', 'id,idReadable,summary',
      expect.objectContaining({ '$top': '100', query: 'auth' })
    );
  });

  it('fetches with full fields when --detailed and renders idReadable + multi-value assignee', async () => {
    mockYtGet.mockResolvedValue([mockIssue]);
    await searchIssues(config, 'auth', { detailed: true });
    expect(mockYtGet).toHaveBeenCalledWith(
      config, '/issues', expect.stringContaining('customFields'),
      expect.objectContaining({ '$top': '30' })
    );
    const inst = toonInstances[0]!;
    expect(inst.array).toHaveBeenCalledWith(
      'issues',
      ['id', 'summary', 'state', 'assignee', 'updated'],
      [expect.objectContaining({ id: 'TW-101', assignee: 'alice, bob' })]
    );
  });

  it('outputs JSON when --json is set', async () => {
    mockYtGet.mockResolvedValue([mockIssue]);
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    await searchIssues(config, 'auth', { json: true });
    expect(logSpy).toHaveBeenCalledWith(JSON.stringify([mockIssue], null, 2));
    logSpy.mockRestore();
  });

  it('shows empty state when no results', async () => {
    mockYtGet.mockResolvedValue([]);
    const { toonEmpty } = await import('../../src/toon.js');
    await searchIssues(config, 'nothinghere', { detailed: false });
    expect(vi.mocked(toonEmpty)).toHaveBeenCalled();
  });
});

describe('createIssue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    toonInstances.length = 0;
  });

  it('resolves project shortName to internal ID and posts to /api/issues', async () => {
    mockYtGet.mockResolvedValue({ id: '78-0' });
    mockYtPost.mockResolvedValue({ id: '95-102', idReadable: 'TW-102', summary: 'New issue' });

    await createIssue(config, { projectId: 'TW', summary: 'New issue' });

    expect(mockYtGet).toHaveBeenCalledWith(config, '/admin/projects/TW', 'id');
    expect(mockYtPost).toHaveBeenCalledWith(
      config,
      '/issues',
      { project: { id: '78-0' }, summary: 'New issue' },
      'id,idReadable,summary'
    );
    const inst = toonInstances[0]!;
    expect(inst.scalar).toHaveBeenCalledWith('created', 'TW-102');
    expect(inst.scalar).toHaveBeenCalledWith('url', 'https://yt.example.com/issue/TW-102');
  });

  it('applies type, priority, assignee, sprint, swimlane, tags, parent, and command via /api/commands', async () => {
    mockYtPost
      .mockResolvedValueOnce({ id: '95-103', idReadable: 'TW-103', summary: 'Bug' })
      .mockResolvedValueOnce({});

    await createIssue(config, {
      projectId: '78-0',
      summary: 'Bug',
      type: 'Bug',
      priority: 'Major',
      assignee: 'alice',
      sprint: 'Sprint 2026-10',
      swimlane: 'Platform',
      tags: ['backend', 'urgent'],
      parent: 'TW-1',
      command: 'State {Open}',
    });

    // Internal ID skips /admin/projects lookup
    expect(mockYtGet).not.toHaveBeenCalled();
    expect(mockYtPost).toHaveBeenNthCalledWith(
      1,
      config,
      '/issues',
      { project: { id: '78-0' }, summary: 'Bug' },
      'id,idReadable,summary'
    );
    expect(mockYtPost).toHaveBeenNthCalledWith(
      2,
      config,
      '/commands',
      {
        issues: [{ id: '95-103' }],
        query: 'Type {Bug} Priority {Major} Assignee alice Sprint {Sprint 2026-10} Swimlane {Platform} tag {backend} tag {urgent} subtask of TW-1 State {Open}',
      }
    );
  });

  it('copies project, fields, tags, and parent epic when --from is provided', async () => {
    mockYtGet.mockResolvedValue({
      id: '95-100',
      idReadable: 'TW-100',
      project: { id: '78-0', shortName: 'TW' },
      customFields: [
        { name: 'Type', value: { name: 'Task' } },
        { name: 'Priority', value: { name: 'High' } },
        { name: 'Severity', value: { name: 'Critical' } },
        { name: 'Source', value: { name: 'Internal' } },
        { name: 'Swimlane', value: { name: 'Core' } },
      ],
      tags: [{ name: 'api' }],
      links: [
        {
          direction: 'INWARD',
          linkType: { name: 'Subtask', targetToSource: 'subtask of' },
          issues: [{ id: '95-1', idReadable: 'TW-1' }],
        },
      ],
    });
    mockYtPost
      .mockResolvedValueOnce({ id: '95-104', idReadable: 'TW-104', summary: 'Follow-up' })
      .mockResolvedValueOnce({});

    await createIssue(config, {
      from: 'TW-100',
      summary: 'Follow-up',
      sprint: 'Sprint 2026-11',
      priority: 'Normal',
    });

    expect(mockYtPost).toHaveBeenNthCalledWith(
      1,
      config,
      '/issues',
      { project: { id: '78-0' }, summary: 'Follow-up' },
      'id,idReadable,summary'
    );
    expect(mockYtPost).toHaveBeenNthCalledWith(
      2,
      config,
      '/commands',
      {
        issues: [{ id: '95-104' }],
        query: 'Type {Task} Priority {Normal} Sprint {Sprint 2026-11} Swimlane {Core} Severity {Critical} Source {Internal} tag {api} subtask of TW-1',
      }
    );
  });

  it('reads description from --description-file', async () => {
    const tmpFile = join(tmpdir(), `yt-desc-${Date.now()}.md`);
    await writeFile(tmpFile, '# Markdown\n`code` & "quotes"', 'utf-8');
    try {
      mockYtPost.mockResolvedValue({ id: '95-105', idReadable: 'TW-105', summary: 'With file' });
      await createIssue(config, { projectId: '78-0', summary: 'With file', descriptionFile: tmpFile });
      expect(mockYtPost).toHaveBeenCalledWith(
        config,
        '/issues',
        { project: { id: '78-0' }, summary: 'With file', description: '# Markdown\n`code` & "quotes"' },
        'id,idReadable,summary'
      );
    } finally {
      await unlink(tmpFile);
    }
  });
});

describe('updateIssue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    toonInstances.length = 0;
  });

  it('posts updated summary and description to /issues/<id>', async () => {
    mockYtPost.mockResolvedValue({ id: '95-101', idReadable: 'TW-101', summary: 'New summary' });
    await updateIssue(config, 'TW-101', { summary: 'New summary', description: 'New body' });
    expect(mockYtPost).toHaveBeenCalledWith(
      config,
      '/issues/TW-101',
      { summary: 'New summary', description: 'New body' },
      'id,idReadable,summary'
    );
    const inst = toonInstances[0]!;
    expect(inst.scalar).toHaveBeenCalledWith('updated', 'TW-101');
    expect(inst.scalar).toHaveBeenCalledWith('url', 'https://yt.example.com/issue/TW-101');
  });

  it('calls toonUsageError when neither summary nor description is provided', async () => {
    await expect(updateIssue(config, 'TW-101', {})).rejects.toThrow(/--summary/);
  });
});

describe('addComment', () => {
  beforeEach(() => { vi.clearAllMocks(); });

  it('posts comment text to issue', async () => {
    mockYtPost.mockResolvedValue({ id: 'c1', text: 'Hello' });
    await addComment(config, 'TW-101', 'Hello');
    expect(mockYtPost).toHaveBeenCalledWith(config, '/issues/TW-101/comments', { text: 'Hello' }, 'id,text');
  });

  it('supports both positional <text> and --text via CLI', async () => {
    mockYtPost.mockResolvedValue({ id: 'c1', text: 'Positional' });
    const prog = new Command();
    registerIssueCommands(prog, async () => config);

    await prog.parseAsync(['node', 'test', 'issue', 'comment', 'TW-101', 'Positional']);
    expect(mockYtPost).toHaveBeenCalledWith(config, '/issues/TW-101/comments', { text: 'Positional' }, 'id,text');

    mockYtPost.mockClear();
    await prog.parseAsync(['node', 'test', 'issue', 'comment', 'TW-101', '--text', 'Flagged']);
    expect(mockYtPost).toHaveBeenCalledWith(config, '/issues/TW-101/comments', { text: 'Flagged' }, 'id,text');
  });
});

describe('executeCommand', () => {
  beforeEach(() => { vi.clearAllMocks(); });

  it('posts command to /api/commands using query field and idReadable', async () => {
    mockYtPost.mockResolvedValue({});
    await executeCommand(config, 'TW-101', 'In Progress');
    expect(mockYtPost).toHaveBeenCalledWith(
      config,
      '/commands',
      { issues: [{ idReadable: 'TW-101' }], query: 'In Progress' }
    );
  });

  it('uses id field when internal ID is passed', async () => {
    mockYtPost.mockResolvedValue({});
    await executeCommand(config, '95-357390', 'In Progress');
    expect(mockYtPost).toHaveBeenCalledWith(
      config,
      '/commands',
      { issues: [{ id: '95-357390' }], query: 'In Progress' }
    );
  });
});
