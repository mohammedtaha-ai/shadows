export async function loadTestRouter() {
  return (await import('@/router')).router
}
