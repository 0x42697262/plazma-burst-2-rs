/** V8 omits inherited counts. A zero inner range overrides its enclosing block. */
export function executions(ranges, offset) {
  let result;
  for (const range of ranges) {
    if (
      range.startOffset <= offset &&
      offset < range.endOffset &&
      (!result ||
        range.endOffset - range.startOffset <=
          result.endOffset - result.startOffset)
    )
      result = range;
  }
  return result?.count ?? 0;
}
