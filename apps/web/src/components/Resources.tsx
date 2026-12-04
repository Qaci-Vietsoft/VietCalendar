import { useState } from 'react';
import type { ReactNode } from 'react';
import { t } from '../i18n';
import type { MessageKey } from '../i18n';
import { vi } from '../i18n/vi';
import type { Resource } from '../lib/types';

export const equipmentName = (code: string) =>
  `equipment.${code}` in vi ? t(`equipment.${code}` as MessageKey) : code;

export const describeResource = (r: Resource) =>
  [
    t(`resource.${r.kind}`),
    r.capacity > 0 && t('resource.seats', { count: r.capacity }),
    t('resource.floorValue', { floor: r.floor }),
    ...r.equipment.map(equipmentName),
  ]
    .filter(Boolean)
    .join(' · ');

/** Floor, capacity and equipment filters over a list of resources. */
export function ResourceFilter(props: {
  resources: Resource[];
  children: (matching: Resource[]) => ReactNode;
}) {
  const [floor, setFloor] = useState('');
  const [capacity, setCapacity] = useState('');
  const [equipment, setEquipment] = useState<string[]>([]);
  const floors = [...new Set(props.resources.map((r) => r.floor))].sort();
  const all = [...new Set(props.resources.flatMap((r) => r.equipment))].sort();
  const matching = props.resources.filter(
    (r) =>
      (!floor || r.floor === floor) &&
      (!capacity || r.capacity >= Number(capacity)) &&
      equipment.every((e) => r.equipment.includes(e)),
  );
  return (
    <>
      <details className="filters">
        <summary>{t('resource.filter')}</summary>
        <div className="pair">
          <label className="field">
            <span>{t('resource.floor')}</span>
            <select value={floor} onChange={(e) => setFloor(e.target.value)}>
              <option value="">{t('resource.anyFloor')}</option>
              {floors.map((f) => (
                <option key={f} value={f}>
                  {t('resource.floorValue', { floor: f })}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t('resource.capacity')}</span>
            <input
              type="number"
              min={0}
              value={capacity}
              onChange={(e) => setCapacity(e.target.value)}
            />
          </label>
        </div>
        <div className="field">
          <span>{t('resource.equipment')}</span>
          {all.map((code) => (
            <label className="choice" key={code}>
              <input
                type="checkbox"
                checked={equipment.includes(code)}
                onChange={(e) =>
                  setEquipment(
                    e.target.checked
                      ? [...equipment, code]
                      : equipment.filter((x) => x !== code),
                  )
                }
              />
              {equipmentName(code)}
            </label>
          ))}
        </div>
      </details>
      {matching.length === 0 && <p className="muted">{t('resource.none')}</p>}
      {props.children(matching)}
    </>
  );
}
