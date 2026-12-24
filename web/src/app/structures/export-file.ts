import { exportStructure } from '@/api/structures'

export async function downloadStructure(id: string, name: string, number?: number) {
  const url = URL.createObjectURL(new Blob([await exportStructure(id, number)], { type: 'application/yaml' }))
  const link = document.createElement('a')
  link.href = url
  link.download = `${name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-')}.yaml`
  link.click()
  URL.revokeObjectURL(url)
}
