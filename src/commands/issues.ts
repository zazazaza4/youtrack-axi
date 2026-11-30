import type { Command } from 'commander';
import { ytGet, ytPost, YtError } from '../client.js';
import { Toon, toonEmpty, toonUsageError, toonError } from '../toon.js';
import type { Config } from '../config.js';
import {
  extractFieldValue,
  extractFieldValues,
  getFieldValue,
  isInternalId,
  isJsonOutput,
  issueId,
  issueUrl,
  printJson,
  resolveTextInput,
  type JsonOpts,
} from '../utils.js';

const DESCRIPTION_TRUNCATE = 800;
const LINKS_PREVIEW_LIMIT = 10;

const ISSUE_BASE_FIELDS = [
  'id',
  'idReadable',
  'summary',
  'description',
  'created',
  'updated',
  'resolved',
  'customFields(name,value(name,text,login,fullName,presentation))',
  'tags(name)',
  'links(direction,linkType(name,sourceToTarget,targetToSource),issues(id,idReadable,summary))',
].join(',');

const ISSUE_FIELDS = `${ISSUE_BASE_FIELDS},comments($count)`;
const ISSUE_FIELDS_WITH_COMMENTS = `${ISSUE_BASE_FIELDS},comments(id,text,created,author(login,fullName))`;
const LIST_FIELDS = 'id,idReadable,summary';
const DETAILED_FIELDS = 'id,idReadable,summary,customFields(name,value(name,text,login,fullName)),created,updated,resolved';
const FROM_ISSUE_FIELDS = [
  'id',
  'idReadable',
  'project(id,shortName)',
  'customFields(name,value(name,text,login,fullName))',
  'tags(name)',
  'links(direction,linkType(name,sourceToTarget,targetToSource),issues(id,idReadable))',
].join(',');

const STANDARD_DISPLAY_FIELDS = new Set(['Type', 'State', 'Priority', 'Assignee', 'Sprint', 'Swimlane']);
const COPYABLE_FROM_FIELDS = ['Type', 'Priority', 'Severity', 'Source', 'Swimlane'];

interface YtComment {
  id: string;
  text: string;
  created?: number;
  author?: { login?: string; fullName?: string };
}

interface YtIssueLink {
  direction?: 'OUTWARD' | 'INWARD' | 'BOTH';
  linkType?: {
    name?: string;
    sourceToTarget?: string;
    targetToSource?: string;
  };
  issues?: Array<{ id: string; idReadable?: string; summary?: string }>;
}

interface YtIssue {
  id: string;
  idReadable?: string;
  summary: string;
  description?: string;
  created?: number;
  updated?: number;
  resolved?: number | null;
  project?: { id: string; shortName?: string };
  customFields?: Array<{ name: string; value: unknown }>;
  tags?: Array<{ name: string }>;
  links?: YtIssueLink[];
  comments?: { $count: number } | YtComment[];
}

function formatDate(ms?: number | null): string {
  if (!ms) return '';
  return new Date(ms).toISOString().split('T')[0] ?? '';
}

function toIssueRef(id: string): { id: string } | { idReadable: string } {
  return isInternalId(id) ? { id } : { idReadable: id };
}

function formatLinkRelation(link: YtIssueLink): string {
  const lt = link.linkType;
  if (!lt) return 'relates to';
  if (link.direction === 'INWARD') return lt.targetToSource || lt.name || 'relates to';
  if (link.direction === 'OUTWARD') return lt.sourceToTarget || lt.name || 'relates to';
  return lt.sourceToTarget || lt.name || 'relates to';
}

function flattenLinks(links?: YtIssueLink[]): Array<{ relation: string; id: string; summary: string }> {
  if (!links?.length) return [];
  const rows: Array<{ relation: string; id: string; summary: string }> = [];
  for (const link of links) {
    if (!link.issues?.length) continue;
    const relation = formatLinkRelation(link);
    for (const linked of link.issues) {
      rows.push({
        relation,
        id: issueId(linked),
        summary: linked.summary ?? '',
      });
    }
  }
  return rows;
}

function findParentIssueId(links?: YtIssueLink[]): string | undefined {
  if (!links?.length) return undefined;
  for (const link of links) {
    if (!link.issues?.length) continue;
    const isSubtaskInward =
      link.direction === 'INWARD' &&
      (link.linkType?.targetToSource?.toLowerCase().includes('subtask') ||
        link.linkType?.name?.toLowerCase() === 'subtask');
    if (isSubtaskInward) {
      const parent = link.issues[0];
      if (parent) return issueId(parent);
    }
  }
  return undefined;
}

export async function resolveProjectId(config: Config, project: string): Promise<string> {
  if (isInternalId(project)) return project;
  try {
    const resolved = await ytGet<{ id: string }>(
      config,
      `/admin/projects/${encodeURIComponent(project)}`,
      'id'
    );
    return resolved.id;
  } catch (e) {
    if (e instanceof YtError && e.statusCode === 404) {
      toonError(`project "${project}" not found`, 'Run `youtrack-axi project list` to see all projects');
    }
    throw e;
  }
}

export interface GetIssueOpts extends JsonOpts {
  full?: boolean;
  comments?: boolean;
  links?: boolean;
  allFields?: boolean;
}

export async function getIssue(
  config: Config,
  id: string,
  opts: GetIssueOpts
): Promise<void> {
  const fields = opts.comments ? ISSUE_FIELDS_WITH_COMMENTS : ISSUE_FIELDS;
  let issue: YtIssue;
  try {
    issue = await ytGet<YtIssue>(config, `/issues/${id}`, fields);
  } catch (e) {
    if (e instanceof YtError && e.statusCode === 404) {
      toonError(`issue ${id} not found`);
    }
    throw e;
  }

  if (isJsonOutput(opts)) {
    printJson(issue);
    return;
  }

  const readableId = issueId(issue);
  const desc = issue.description ?? '';
  const truncated = !opts.full && desc.length > DESCRIPTION_TRUNCATE;
  const descDisplay = truncated ? desc.slice(0, DESCRIPTION_TRUNCATE) + '...' : desc;

  const t = new Toon();
  t.scalar('id', readableId)
    .scalar('url', issueUrl(config, readableId))
    .scalar('summary', issue.summary);

  const issueType = getFieldValue(issue, 'Type');
  if (issueType) t.scalar('type', issueType);

  t.scalar('state', getFieldValue(issue, 'State'))
    .scalar('priority', getFieldValue(issue, 'Priority'))
    .scalar('assignee', getFieldValue(issue, 'Assignee') || '<unassigned>');

  const sprint = getFieldValue(issue, 'Sprint');
  if (sprint) t.scalar('sprint', sprint);

  const swimlane = getFieldValue(issue, 'Swimlane');
  if (swimlane) t.scalar('swimlane', swimlane);

  if (issue.tags?.length) {
    t.scalar('tags', issue.tags.map(tag => tag.name).join(', '));
  }

  if (opts.allFields && issue.customFields?.length) {
    for (const cf of issue.customFields) {
      if (STANDARD_DISPLAY_FIELDS.has(cf.name)) continue;
      const val = extractFieldValue(cf.value);
      if (val) t.scalar(cf.name, val);
    }
  }

  t.scalar('created', formatDate(issue.created))
    .scalar('updated', formatDate(issue.updated));

  if (desc) {
    t.scalar('description', descDisplay);
    if (truncated) {
      t.scalar('  ...', `(truncated, ${desc.length} chars total)`);
    }
  }

  const hints: string[] = [];
  if (truncated) {
    hints.push(`Run \`youtrack-axi issue get ${readableId} --full\` to see complete description`);
  }

  const flatLinks = flattenLinks(issue.links);
  if (flatLinks.length > 0) {
    const showAllLinks = opts.links || flatLinks.length <= LINKS_PREVIEW_LIMIT;
    const linksToShow = showAllLinks ? flatLinks : flatLinks.slice(0, LINKS_PREVIEW_LIMIT);
    t.blank().array('links', ['relation', 'id', 'summary'], linksToShow, { total: flatLinks.length });
    if (!showAllLinks) {
      hints.push(`Run \`youtrack-axi issue get ${readableId} --links\` to see all ${flatLinks.length} links`);
    }
  }

  if (opts.comments && Array.isArray(issue.comments)) {
    if (issue.comments.length === 0) {
      t.scalar('comments', 0);
    } else {
      t.blank().array(
        'comments',
        ['author', 'created', 'text'],
        issue.comments.map(c => ({
          author: c.author?.login ?? c.author?.fullName ?? '',
          created: formatDate(c.created),
          text: (c.text ?? '').replace(/\r?\n/g, '\\n'),
        }))
      );
    }
  } else {
    const commentCount = Array.isArray(issue.comments)
      ? issue.comments.length
      : (issue.comments?.$count ?? 0);
    t.scalar('comments', commentCount);
    if (commentCount > 0) {
      hints.push(`Run \`youtrack-axi issue get ${readableId} --comments\` to see comments`);
    }
  }

  if (hints.length > 0) {
    t.blank().help(hints);
  }

  t.print();
}

export interface SearchIssuesOpts extends JsonOpts {
  detailed?: boolean;
}

export async function searchIssues(
  config: Config,
  query: string,
  opts: SearchIssuesOpts
): Promise<void> {
  const fields = opts.detailed ? DETAILED_FIELDS : LIST_FIELDS;
  const top = opts.detailed ? '30' : '100';

  const results = await ytGet<YtIssue[]>(config, '/issues', fields, {
    query,
    '$top': top,
  });

  if (isJsonOutput(opts)) {
    printJson(results);
    return;
  }

  if (results.length === 0) {
    toonEmpty('issues', `0 issues matching "${query}"`);
    return;
  }

  if (opts.detailed) {
    const rows = results.map(i => ({
      id: issueId(i),
      summary: i.summary,
      state: getFieldValue(i, 'State'),
      assignee: getFieldValue(i, 'Assignee') || '<unassigned>',
      updated: formatDate(i.updated),
    }));
    new Toon()
      .array('issues', ['id', 'summary', 'state', 'assignee', 'updated'], rows)
      .help(['Run `youtrack-axi issue get <id>` for full details'])
      .print();
  } else {
    const rows = results.map(i => ({ id: issueId(i), summary: i.summary }));
    new Toon()
      .array('issues', ['id', 'summary'], rows)
      .help(['Run `youtrack-axi issue get <id>` for full details'])
      .print();
  }
}

export interface CreateIssueOpts extends JsonOpts {
  projectId?: string;
  summary: string;
  description?: string;
  descriptionFile?: string;
  type?: string;
  priority?: string;
  assignee?: string;
  sprint?: string;
  swimlane?: string;
  tags?: string[];
  parent?: string;
  command?: string;
  from?: string;
}

function buildCommandParts(opts: {
  type?: string;
  priority?: string;
  assignee?: string;
  sprint?: string;
  swimlane?: string;
  extraFields?: Array<{ name: string; value: string }>;
  tags?: string[];
  parent?: string;
  command?: string;
}): string[] {
  const parts: string[] = [];
  if (opts.type) parts.push(`Type {${opts.type}}`);
  if (opts.priority) parts.push(`Priority {${opts.priority}}`);
  if (opts.assignee) {
    const a = /\s/.test(opts.assignee) ? `{${opts.assignee}}` : opts.assignee;
    parts.push(`Assignee ${a}`);
  }
  if (opts.sprint) parts.push(`Sprint {${opts.sprint}}`);
  if (opts.swimlane) parts.push(`Swimlane {${opts.swimlane}}`);

  if (opts.extraFields?.length) {
    for (const f of opts.extraFields) {
      parts.push(`${f.name} {${f.value}}`);
    }
  }

  if (opts.tags?.length) {
    const seen = new Set<string>();
    for (const tag of opts.tags) {
      if (!tag || seen.has(tag)) continue;
      seen.add(tag);
      parts.push(`tag {${tag}}`);
    }
  }

  if (opts.parent) parts.push(`subtask of ${opts.parent}`);
  if (opts.command) parts.push(opts.command);
  return parts;
}

export async function createIssue(
  config: Config,
  opts: CreateIssueOpts
): Promise<void> {
  let refIssue: YtIssue | undefined;
  if (opts.from) {
    try {
      refIssue = await ytGet<YtIssue>(config, `/issues/${opts.from}`, FROM_ISSUE_FIELDS);
    } catch (e) {
      if (e instanceof YtError && e.statusCode === 404) {
        toonError(`reference issue ${opts.from} not found`);
      }
      throw e;
    }
  }

  let resolvedProjectId: string;
  if (opts.projectId) {
    resolvedProjectId = await resolveProjectId(config, opts.projectId);
  } else if (refIssue?.project?.id) {
    resolvedProjectId = refIssue.project.id;
  } else if (config.defaultProject) {
    resolvedProjectId = await resolveProjectId(config, config.defaultProject);
  } else {
    toonUsageError('--project is required (or pass --from <id> or set defaultProject via `youtrack-axi setup`)');
  }

  const description = await resolveTextInput(opts.description, opts.descriptionFile);

  const body: Record<string, unknown> = {
    project: { id: resolvedProjectId },
    summary: opts.summary,
  };
  if (description !== undefined) body['description'] = description;

  const created = await ytPost<{ id: string; idReadable?: string; summary: string }>(
    config,
    '/issues',
    body,
    'id,idReadable,summary'
  );

  // Merge fields from reference issue (--from) with explicit CLI overrides
  let type = opts.type;
  let priority = opts.priority;
  let swimlane = opts.swimlane;
  const extraFields: Array<{ name: string; value: string }> = [];
  const tags: string[] = [];
  let parent = opts.parent;

  if (refIssue) {
    for (const fieldName of COPYABLE_FROM_FIELDS) {
      const cf = refIssue.customFields?.find(f => f.name === fieldName);
      if (!cf) continue;
      const vals = extractFieldValues(cf.value);
      if (vals.length === 0) continue;

      if (fieldName === 'Type' && !type) {
        type = vals[0];
      } else if (fieldName === 'Priority' && !priority) {
        priority = vals[0];
      } else if (fieldName === 'Swimlane' && !swimlane) {
        swimlane = vals[0];
      } else if (fieldName !== 'Type' && fieldName !== 'Priority' && fieldName !== 'Swimlane') {
        for (const v of vals) {
          extraFields.push({ name: fieldName, value: v });
        }
      }
    }

    if (refIssue.tags?.length) {
      for (const tag of refIssue.tags) {
        tags.push(tag.name);
      }
    }

    if (!parent) {
      parent = findParentIssueId(refIssue.links);
    }
  }

  if (opts.tags?.length) {
    tags.push(...opts.tags);
  }

  const cmdParts = buildCommandParts({
    type,
    priority,
    assignee: opts.assignee,
    sprint: opts.sprint,
    swimlane,
    extraFields,
    tags,
    parent,
    command: opts.command,
  });

  const appliedCommand = cmdParts.join(' ');
  if (appliedCommand) {
    await ytPost(config, '/commands', {
      issues: [{ id: created.id }],
      query: appliedCommand,
    });
  }

  const readableId = issueId(created);
  const url = issueUrl(config, readableId);

  if (isJsonOutput(opts)) {
    printJson({
      ...created,
      idReadable: readableId,
      url,
      ...(appliedCommand ? { appliedCommand } : {}),
    });
    return;
  }

  const t = new Toon()
    .scalar('created', readableId)
    .scalar('url', url)
    .scalar('summary', created.summary);
  if (appliedCommand) {
    t.scalar('applied', appliedCommand);
  }
  t.help([`Run \`youtrack-axi issue get ${readableId}\` to view`]).print();
}

export interface UpdateIssueOpts extends JsonOpts {
  summary?: string;
  description?: string;
  descriptionFile?: string;
}

export async function updateIssue(
  config: Config,
  id: string,
  opts: UpdateIssueOpts
): Promise<void> {
  const description = await resolveTextInput(opts.description, opts.descriptionFile);
  const body: Record<string, unknown> = {};
  if (opts.summary !== undefined) body['summary'] = opts.summary;
  if (description !== undefined) body['description'] = description;

  if (Object.keys(body).length === 0) {
    toonUsageError('provide at least one of --summary, --description, or --description-file');
  }

  let updated: { id: string; idReadable?: string; summary: string };
  try {
    updated = await ytPost<{ id: string; idReadable?: string; summary: string }>(
      config,
      `/issues/${id}`,
      body,
      'id,idReadable,summary'
    );
  } catch (e) {
    if (e instanceof YtError && e.statusCode === 404) {
      toonError(`issue ${id} not found`);
    }
    throw e;
  }

  const readableId = issueId(updated);
  const url = issueUrl(config, readableId);

  if (isJsonOutput(opts)) {
    printJson({ ...updated, idReadable: readableId, url });
    return;
  }

  new Toon()
    .scalar('updated', readableId)
    .scalar('url', url)
    .scalar('summary', updated.summary)
    .help([`Run \`youtrack-axi issue get ${readableId}\` to view`])
    .print();
}

export async function addComment(
  config: Config,
  id: string,
  text: string,
  opts: JsonOpts = {}
): Promise<void> {
  const created = await ytPost<{ id: string; text: string }>(
    config,
    `/issues/${id}/comments`,
    { text },
    'id,text'
  );
  if (isJsonOutput(opts)) {
    printJson(created);
    return;
  }
  new Toon().scalar('comment', `added to ${id}`).print();
}

export async function executeCommand(
  config: Config,
  id: string,
  command: string,
  opts: JsonOpts = {}
): Promise<void> {
  const result = await ytPost<unknown>(config, '/commands', {
    issues: [toIssueRef(id)],
    query: command,
  });
  if (isJsonOutput(opts)) {
    printJson(result);
    return;
  }
  new Toon().scalar('command', `applied "${command}" to ${id}`).print();
}

export interface FilterIssuesOpts extends JsonOpts {
  projectId: string;
  state?: string;
  assignee?: string;
  priority?: string;
}

export async function filterIssues(
  config: Config,
  opts: FilterIssuesOpts
): Promise<void> {
  const parts = [`project: ${opts.projectId}`];
  if (opts.state) parts.push(`State: {${opts.state}}`);
  if (opts.assignee) parts.push(`Assignee: ${opts.assignee}`);
  if (opts.priority) parts.push(`Priority: {${opts.priority}}`);

  await searchIssues(config, parts.join(' '), { detailed: true, json: opts.json, raw: opts.raw });
}

function collectList(val: string, prev: string[]): string[] {
  return [...prev, val];
}

export function registerIssueCommands(program: Command, getConfig: () => Promise<Config>): void {
  const issue = program.command('issue').description('Manage issues');

  issue
    .command('get <id>')
    .description('Get issue details')
    .option('--full', 'Show full description without truncation')
    .option('--comments', 'Include comment texts')
    .option('--links', 'Show all issue links without truncation')
    .option('--all-fields', 'Include all non-empty custom fields')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue get TW-101
  youtrack-axi issue get TW-101 --full --comments --all-fields
  youtrack-axi issue get TW-101 --json`)
    .action(async (id: string, opts: GetIssueOpts) => {
      await getIssue(await getConfig(), id, opts);
    });

  issue
    .command('search <query>')
    .description('Search issues by YouTrack query string')
    .option('--detailed', 'Return full fields, limit 30')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue search "auth timeout"
  youtrack-axi issue search "#Unresolved assignee: me" --detailed`)
    .action(async (query: string, opts: SearchIssuesOpts) => {
      await searchIssues(await getConfig(), query, opts);
    });

  issue
    .command('create')
    .description('Create a new issue')
    .option('--project <shortName>', 'Project short name or ID (defaults to --from project or defaultProject)')
    .requiredOption('--summary <text>', 'Issue summary')
    .option('--description <text>', 'Issue description (markdown, or "-" to read from stdin)')
    .option('--description-file <path>', 'Read issue description from a file')
    .option('--type <name>', 'Issue type (e.g. Bug, Feature, Task)')
    .option('--priority <name>', 'Priority (e.g. Major, Minor, Critical)')
    .option('--assignee <login>', 'Assignee login')
    .option('--sprint <name>', 'Sprint name')
    .option('--swimlane <name>', 'Swimlane name')
    .option('--tag <name>', 'Add tag (repeatable)', collectList, [] as string[])
    .option('--parent <id>', 'Parent epic/issue ID (links as subtask)')
    .option('--command <cmd>', 'Additional YouTrack command to apply after creation')
    .option('--from <id>', 'Copy project, Type, Priority, Severity, Source, Swimlane, tags, and parent from an existing issue')
    .option('--json', 'Output JSON')
    .option('--raw', 'Output JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue create --project TW --summary "Fix login timeout"
  youtrack-axi issue create --project TW --summary "Add feature" --type Feature --priority Minor --sprint "Sprint 10" --tag backend --parent TW-1
  youtrack-axi issue create --from TW-101 --summary "Follow-up task" --sprint "Sprint 11" --description-file ./desc.md`)
    .action(async (opts: {
      project?: string;
      summary: string;
      description?: string;
      descriptionFile?: string;
      type?: string;
      priority?: string;
      assignee?: string;
      sprint?: string;
      swimlane?: string;
      tag?: string[];
      parent?: string;
      command?: string;
      from?: string;
      json?: boolean;
      raw?: boolean;
    }) => {
      await createIssue(await getConfig(), {
        projectId: opts.project,
        summary: opts.summary,
        description: opts.description,
        descriptionFile: opts.descriptionFile,
        type: opts.type,
        priority: opts.priority,
        assignee: opts.assignee,
        sprint: opts.sprint,
        swimlane: opts.swimlane,
        tags: opts.tag,
        parent: opts.parent,
        command: opts.command,
        from: opts.from,
        json: opts.json,
        raw: opts.raw,
      });
    });

  issue
    .command('update <id>')
    .description('Update issue summary and/or description')
    .option('--summary <text>', 'New issue summary')
    .option('--description <text>', 'New issue description (markdown, or "-" to read from stdin)')
    .option('--description-file <path>', 'Read new issue description from a file')
    .option('--json', 'Output JSON')
    .option('--raw', 'Output JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue update TW-101 --summary "Updated summary"
  youtrack-axi issue update TW-101 --description-file ./updated.md
  cat desc.md | youtrack-axi issue update TW-101 --description -`)
    .action(async (id: string, opts: UpdateIssueOpts) => {
      await updateIssue(await getConfig(), id, opts);
    });

  issue
    .command('comment <id> [text]')
    .description('Add a comment to an issue')
    .option('--text <text>', 'Comment text (markdown supported, or "-" to read from stdin)')
    .option('--text-file <path>', 'Read comment text from a file')
    .option('--json', 'Output JSON')
    .option('--raw', 'Output JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue comment TW-101 "Fixed in branch fix/auth-timeout"
  youtrack-axi issue comment TW-101 --text "Fixed in branch fix/auth-timeout"
  youtrack-axi issue comment TW-101 --text-file ./comment.md`)
    .action(async (id: string, text: string | undefined, opts: { text?: string; textFile?: string; json?: boolean; raw?: boolean }) => {
      const resolved = await resolveTextInput(text ?? opts.text, opts.textFile);
      if (!resolved) {
        toonUsageError('comment text is required: pass positional <text>, --text <text>, or --text-file <path>');
      }
      await addComment(await getConfig(), id, resolved, { json: opts.json, raw: opts.raw });
    });

  issue
    .command('command <id>')
    .description('Apply a YouTrack command to an issue')
    .requiredOption('--command <cmd>', 'Command string (e.g. "In Progress", "assign to me")')
    .option('--json', 'Output JSON')
    .option('--raw', 'Output JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue command TW-101 --command "In Progress"
  youtrack-axi issue command TW-101 --command "assign to alice"`)
    .action(async (id: string, opts: { command: string; json?: boolean; raw?: boolean }) => {
      await executeCommand(await getConfig(), id, opts.command, { json: opts.json, raw: opts.raw });
    });

  issue
    .command('filter')
    .description('Filter issues by structured criteria')
    .option('--project <id>', 'Project short name (defaults to config defaultProject)')
    .option('--state <name>', 'Filter by state (e.g. "In Progress")')
    .option('--assignee <login>', 'Filter by assignee login')
    .option('--priority <name>', 'Filter by priority (e.g. Major)')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi issue filter --project TW --state "In Progress"
  youtrack-axi issue filter --assignee alice --priority Major`)
    .action(async (opts: { project?: string; state?: string; assignee?: string; priority?: string; json?: boolean; raw?: boolean }) => {
      const config = await getConfig();
      const projectId = opts.project ?? config.defaultProject;
      if (!projectId) {
        toonUsageError('--project is required (or set defaultProject via `youtrack-axi setup`)');
      }
      await filterIssues(config, {
        projectId,
        state: opts.state,
        assignee: opts.assignee,
        priority: opts.priority,
        json: opts.json,
        raw: opts.raw,
      });
    });
}
