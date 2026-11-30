import { readFile } from 'node:fs/promises';
import { toonError } from './toon.js';
import type { Config } from './config.js';

export interface JsonOpts {
  json?: boolean;
  raw?: boolean;
}

export function isJsonOutput(opts?: JsonOpts): boolean {
  return Boolean(opts?.json || opts?.raw);
}

export function printJson(data: unknown): void {
  console.log(JSON.stringify(data, null, 2));
}

export function issueId(issue: { id: string; idReadable?: string }): string {
  return issue.idReadable ?? issue.id;
}

export function issueUrl(config: Config, id: string): string {
  return `${config.url}/issue/${id}`;
}

export function isInternalId(id: string): boolean {
  return /^\d+-\d+$/.test(id);
}

function extractSingleValue(v: unknown): string {
  if (v == null) return '';
  if (typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean') {
    return String(v);
  }
  if (typeof v === 'object') {
    const obj = v as Record<string, unknown>;
    if (typeof obj['login'] === 'string') return obj['login'];
    if (typeof obj['name'] === 'string') return obj['name'];
    if (typeof obj['fullName'] === 'string') return obj['fullName'];
    if (typeof obj['text'] === 'string') return obj['text'];
    if (typeof obj['presentation'] === 'string') return obj['presentation'];
  }
  return '';
}

export function extractFieldValue(value: unknown): string {
  if (value == null) return '';
  if (Array.isArray(value)) {
    return value.map(extractSingleValue).filter(Boolean).join(', ');
  }
  return extractSingleValue(value);
}

export function extractFieldValues(value: unknown): string[] {
  if (value == null) return [];
  if (Array.isArray(value)) {
    return value.map(extractSingleValue).filter(Boolean);
  }
  const single = extractSingleValue(value);
  return single ? [single] : [];
}

export function getFieldValue(
  issue: { customFields?: Array<{ name: string; value: unknown }> },
  fieldName: string
): string {
  const field = issue.customFields?.find(f => f.name === fieldName);
  if (!field) return '';
  return extractFieldValue(field.value);
}

export async function readStdin(): Promise<string> {
  const chunks: Buffer[] = [];
  for await (const chunk of process.stdin) {
    chunks.push(typeof chunk === 'string' ? Buffer.from(chunk) : chunk);
  }
  return Buffer.concat(chunks).toString('utf-8');
}

export async function resolveTextInput(
  value?: string,
  filePath?: string
): Promise<string | undefined> {
  if (filePath !== undefined) {
    try {
      return await readFile(filePath, 'utf-8');
    } catch (err) {
      const reason = err instanceof Error ? err.message : String(err);
      toonError(`cannot read file "${filePath}": ${reason}`);
    }
  }
  if (value === '-') {
    return await readStdin();
  }
  return value;
}
