import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('../../src/client.js', () => ({ ytGet: vi.fn(), YtError: class YtError extends Error {
  statusCode: number;
  constructor(s: number, m: string) { super(m); this.statusCode = s; this.name = 'YtError'; }
} }));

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
  toonError: vi.fn((msg: string) => { throw new Error(msg); }),
}));

import { ytGet } from '../../src/client.js';
import {
  listProjects,
  getProjectByName,
  getProjectIssues,
  getFieldValues,
} from '../../src/commands/projects.js';
import type { Config } from '../../src/config.js';

const mockYtGet = vi.mocked(ytGet);
const config: Config = { url: 'https://yt.example.com', token: 'perm:abc' };

const mockProjects = [
  { id: 'p1', name: 'Teamwork', shortName: 'TW' },
  { id: 'p2', name: 'Demo', shortName: 'DEMO' },
];

describe('listProjects', () => {
  beforeEach(() => { vi.clearAllMocks(); toonInstances.length = 0; });

  it('fetches /admin/projects with correct params', async () => {
    mockYtGet.mockResolvedValue(mockProjects);
    await listProjects(config);
    expect(mockYtGet).toHaveBeenCalledWith(config, '/admin/projects', 'id,name,shortName', { '$top': '100' });
  });

  it('outputs JSON when --json is set', async () => {
    mockYtGet.mockResolvedValue(mockProjects);
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    await listProjects(config, { json: true });
    expect(logSpy).toHaveBeenCalledWith(JSON.stringify(mockProjects, null, 2));
    logSpy.mockRestore();
  });

  it('shows empty state when no projects', async () => {
    mockYtGet.mockResolvedValue([]);
    const { toonEmpty } = await import('../../src/toon.js');
    await listProjects(config);
    expect(vi.mocked(toonEmpty)).toHaveBeenCalledWith('projects', expect.stringContaining('0'));
  });
});

describe('getProjectByName', () => {
  beforeEach(() => { vi.clearAllMocks(); toonInstances.length = 0; });

  it('finds project by name (case-insensitive) and fetches detail', async () => {
    mockYtGet
      .mockResolvedValueOnce(mockProjects)
      .mockResolvedValueOnce(mockProjects[0]);
    await getProjectByName(config, 'teamwork');
    expect(mockYtGet).toHaveBeenCalledTimes(2);
  });

  it('calls toonError when name not found', async () => {
    mockYtGet.mockResolvedValue(mockProjects);
    const { toonError } = await import('../../src/toon.js');
    await expect(getProjectByName(config, 'nonexistent')).rejects.toThrow();
    expect(vi.mocked(toonError)).toHaveBeenCalled();
  });
});

describe('getProjectIssues', () => {
  beforeEach(() => { vi.clearAllMocks(); toonInstances.length = 0; });

  it('searches with project filter and requests idReadable', async () => {
    mockYtGet.mockResolvedValue([]);
    await getProjectIssues(config, 'TW');
    expect(mockYtGet).toHaveBeenCalledWith(
      config, '/issues', expect.stringContaining('idReadable'),
      expect.objectContaining({ query: 'project: TW #Unresolved' })
    );
  });
});

describe('getFieldValues', () => {
  beforeEach(() => { vi.clearAllMocks(); toonInstances.length = 0; });

  it('fetches all values ($top: -1) and excludes archived by default', async () => {
    mockYtGet
      .mockResolvedValueOnce([{ id: 'cf-1', field: { name: 'Sprint' } }])
      .mockResolvedValueOnce([
        { name: 'Sprint 2022-01', archived: true },
        { name: 'Sprint 2026-10', archived: false },
        { name: 'Sprint 2026-11' },
      ]);

    await getFieldValues(config, 'TW', 'Sprint');

    expect(mockYtGet).toHaveBeenNthCalledWith(
      2,
      config,
      '/admin/projects/TW/customFields/cf-1/bundle/values',
      'name,archived',
      { '$top': '-1' }
    );
    const inst = toonInstances[0]!;
    expect(inst.array).toHaveBeenCalledWith('values', ['name'], [
      { name: 'Sprint 2026-10' },
      { name: 'Sprint 2026-11' },
    ]);
  });

  it('includes archived values when includeArchived is true', async () => {
    mockYtGet
      .mockResolvedValueOnce([{ id: 'cf-1', field: { name: 'Sprint' } }])
      .mockResolvedValueOnce([
        { name: 'Sprint 2022-01', archived: true },
        { name: 'Sprint 2026-10', archived: false },
      ]);

    await getFieldValues(config, 'TW', 'Sprint', { includeArchived: true });
    const inst = toonInstances[0]!;
    expect(inst.array).toHaveBeenCalledWith('values', ['name'], [
      { name: 'Sprint 2022-01' },
      { name: 'Sprint 2026-10' },
    ]);
  });
});
