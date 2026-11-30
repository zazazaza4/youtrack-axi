import { describe, it, expect } from 'vitest';
import {
  extractFieldValue,
  extractFieldValues,
  getFieldValue,
  isInternalId,
  issueId,
  issueUrl,
} from '../src/utils.js';

describe('utils', () => {
  it('extractFieldValue handles single object, multi-value array, primitives, and null', () => {
    expect(extractFieldValue(null)).toBe('');
    expect(extractFieldValue(undefined)).toBe('');
    expect(extractFieldValue({ name: 'In Progress' })).toBe('In Progress');
    expect(extractFieldValue({ login: 'alice', fullName: 'Alice Smith', name: 'Alice Smith' })).toBe('alice');
    expect(extractFieldValue([{ login: 'alice' }, { login: 'bob' }])).toBe('alice, bob');
    expect(extractFieldValue([{ name: 'Sprint 1' }, { name: 'Sprint 2' }])).toBe('Sprint 1, Sprint 2');
    expect(extractFieldValue([])).toBe('');
    expect(extractFieldValue({ presentation: '2h 30m' })).toBe('2h 30m');
    expect(extractFieldValue(42)).toBe('42');
  });

  it('extractFieldValues returns string array', () => {
    expect(extractFieldValues([{ name: 'A' }, { name: 'B' }])).toEqual(['A', 'B']);
    expect(extractFieldValues({ name: 'Solo' })).toEqual(['Solo']);
    expect(extractFieldValues(null)).toEqual([]);
  });

  it('getFieldValue finds named field in customFields', () => {
    const issue = {
      customFields: [
        { name: 'Assignee', value: [{ login: 'alice' }] },
        { name: 'State', value: { name: 'Open' } },
      ],
    };
    expect(getFieldValue(issue, 'Assignee')).toBe('alice');
    expect(getFieldValue(issue, 'State')).toBe('Open');
    expect(getFieldValue(issue, 'Missing')).toBe('');
  });

  it('issueId prefers idReadable over id', () => {
    expect(issueId({ id: '95-1', idReadable: 'plich-100' })).toBe('plich-100');
    expect(issueId({ id: '95-1' })).toBe('95-1');
  });

  it('issueUrl builds direct issue link', () => {
    expect(issueUrl({ url: 'https://youtrack.vmtz.io', token: 'x' }, 'plich-119799')).toBe(
      'https://youtrack.vmtz.io/issue/plich-119799'
    );
  });

  it('isInternalId detects YouTrack DB IDs vs readable IDs', () => {
    expect(isInternalId('78-0')).toBe(true);
    expect(isInternalId('95-357390')).toBe(true);
    expect(isInternalId('plich-119799')).toBe(false);
    expect(isInternalId('TW')).toBe(false);
  });
});
