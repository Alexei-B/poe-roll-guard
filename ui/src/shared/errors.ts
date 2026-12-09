/** The text of something that was thrown or rejected. */
export function messageOf(error: unknown): string {
  if (typeof error === 'string') {
    return error;
  }

  return error instanceof Error ? error.message : 'Something went wrong.';
}
