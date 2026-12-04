import { useState } from "react";
import { Puzzle } from "lucide-react";
import { loaderNames, ModKind } from "../lib/api";
import { selectedInstance, useData } from "../store/instances";
import { useUi } from "../store/ui";
import { Button } from "../components/ui";
import { kinds, ModManager, Pills, selectClass } from "../components/ModManager";

export function Mods() {
  const inst = useData(selectedInstance);
  const { instances, select } = useData();
  const setPage = useUi((s) => s.setPage);
  const [kind, setKind] = useState<ModKind>("mod");

  if (!inst) {
    return (
      <div className="p-5 lg:p-8">
        <h1 className="text-2xl font-bold">มอด</h1>
        <div className="glass mt-6 grid place-items-center gap-3 rounded-2xl p-12 text-center">
          <Puzzle size={40} className="text-muted" />
          <p className="text-muted">กรุณาสร้าง Instance ก่อนติดตั้งมอด</p>
          <Button variant="primary" onClick={() => setPage("instances")}>
            ไปยังหน้า Instances
          </Button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-5 p-5 lg:p-8">
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-bold">มอด</h1>
        <select
          value={inst.id}
          onChange={(e) => select(e.target.value)}
          className={`${selectClass} max-w-64`}
          aria-label="instance"
        >
          {instances.map((i) => (
            <option key={i.id} value={i.id} className="bg-[#14172a]">
              {i.name} — {loaderNames[i.loader]} {i.version}
            </option>
          ))}
        </select>
        <div className="ml-auto">
          <Pills
            value={kind}
            onChange={setKind}
            items={kinds.map((k) => ({
              id: k.id,
              label: (
                <>
                  <k.icon size={14} /> {k.label}
                </>
              ),
            }))}
          />
        </div>
      </div>
      <ModManager key={`${inst.id}-${kind}`} inst={inst} kind={kind} />
    </div>
  );
}
