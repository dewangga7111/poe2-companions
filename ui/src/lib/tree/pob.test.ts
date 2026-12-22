// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { decodePobCode, encodePobCode, isLink, parsePobXml, buildPobXml, exportPobCode } from './pob'

const XML = `<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
  <Build level="42" className="Duelist" ascendClassName="None"/>
  <Tree activeSpec="2">
    <Spec title="Level 20" treeVersion="1_0" classId="3" ascendClassId="0" nodes="10364,59915">
    </Spec>
    <Spec title="Final" treeVersion="1_0" classId="3" ascendClassId="1" nodes="10364,59915,7741">
      <WeaponSet1 nodes="7741"/>
      <Overrides>
        <AttributeOverride strNodes="10909" dexNodes="" intNodes="16489,17248"/>
      </Overrides>
    </Spec>
  </Tree>
</PathOfBuilding2>`

describe('PoB2 code', () => {
  it('round-trips through encode and decode', async () => {
    const code = await encodePobCode(XML)
    expect(code).not.toMatch(/[+/]/) // base64url alphabet
    expect(await decodePobCode(code)).toBe(XML)
  })

  it('accepts codes with whitespace and line breaks', async () => {
    const code = await encodePobCode(XML)
    const wrapped = code.replace(/(.{20})/g, '$1\n  ')
    expect(await decodePobCode(wrapped)).toBe(XML)
  })

  it('rejects garbage with a readable error', async () => {
    await expect(decodePobCode('not a code!!')).rejects.toThrow(/PoB code/)
  })

  it('parses build, specs, weapon sets and attribute choices', () => {
    const b = parsePobXml(XML)
    expect(b.className).toBe('Duelist')
    expect(b.level).toBe(42)
    expect(b.specs.map((s) => s.title)).toEqual(['Level 20', 'Final'])
    expect(b.activeSpec).toBe(1)
    const final = b.specs[1]
    expect(final.nodes).toEqual(['10364', '59915', '7741'])
    expect(final.weaponSets).toEqual({ '7741': 1 })
    expect(final.attributes).toEqual({ str: ['10909'], dex: [], int: ['16489', '17248'] })
  })

  it('tells PoE1 builds apart', () => {
    expect(() => parsePobXml('<PathOfBuilding><Tree/></PathOfBuilding>')).toThrow(/PoE1/)
  })

  it('needs at least one spec', () => {
    expect(() => parsePobXml('<PathOfBuilding2><Tree/></PathOfBuilding2>')).toThrow(/Spec/)
  })

  it('detects share links', () => {
    expect(isLink(' https://pobb.in/abc ')).toBe(true)
    expect(isLink('eNrtfQl...')).toBe(false)
  })
})

describe('export', () => {
  const build = {
    title: 'Dari log <Hero & co>',
    className: 'Warrior',
    classId: 1,
    level: 31,
    treeVersion: '1.0.0',
    nodes: ['100', '200', '300'],
  }

  it('writes a build PoB2 reads back', async () => {
    const parsed = parsePobXml(await decodePobCode(await exportPobCode(build)))
    expect(parsed.className).toBe('Warrior')
    expect(parsed.level).toBe(31)
    expect(parsed.specs).toHaveLength(1)
    expect(parsed.specs[0]).toMatchObject({
      title: build.title,
      nodes: build.nodes,
      classId: 1,
      ascendClassId: 0,
      treeVersion: '1_0',
    })
  })

  it('escapes attribute text', () => {
    expect(buildPobXml(build)).toContain('title="Dari log &lt;Hero &amp; co&gt;"')
  })

  it('carries the ascendancy and attribute picks', async () => {
    const xml = buildPobXml({
      ...build,
      ascendancy: { index: 3, name: 'Smith of Kitava' },
      attributes: { '100': 'str', '300': 'int', '999': 'dex' },
    })
    const parsed = parsePobXml(await decodePobCode(await encodePobCode(xml)))
    expect(parsed.ascendClassName).toBe('Smith of Kitava')
    expect(parsed.specs[0].ascendClassId).toBe(3)
    // a pick for a node outside the tree is left out
    expect(parsed.specs[0].attributes).toEqual({ str: ['100'], dex: [], int: ['300'] })
  })
})
