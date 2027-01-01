import { Canvas, useFrame } from "@react-three/fiber";
import { useLayoutEffect, useRef } from "react";
import * as THREE from "three";
import type { Theme } from "./theme";

const MATRIX = new THREE.Matrix4();

function Particles({ points, theme, turning }: { points: [number, number, number][]; theme: Theme; turning: boolean }) {
  const group = useRef<THREE.Group>(null);
  const mesh = useRef<THREE.InstancedMesh>(null);
  useLayoutEffect(() => {
    const m = mesh.current;
    if (!m) return;
    points.forEach(([x, y, z], i) => m.setMatrixAt(i, MATRIX.makeTranslation(x - 0.5, y - 0.5, z - 0.5)));
    m.instanceMatrix.needsUpdate = true;
  }, [points]);
  useFrame((_, dt) => {
    if (group.current && turning) group.current.rotation.y += 0.25 * Math.min(dt, 0.1);
  });
  return (
    <group ref={group} rotation={[0.35, 0.5, 0]}>
      <instancedMesh key={points.length} ref={mesh} args={[undefined, undefined, points.length]} frustumCulled={false}>
        <sphereGeometry args={[0.013, 12, 8]} />
        <meshStandardMaterial color={theme.inks.primary} roughness={0.35} />
      </instancedMesh>
      <lineSegments>
        <edgesGeometry args={[new THREE.BoxGeometry(1, 1, 1)]} />
        <lineBasicMaterial color={theme.inks.muted} />
      </lineSegments>
    </group>
  );
}

export default function Cloud({ points, theme, turning }: { points: [number, number, number][]; theme: Theme; turning: boolean }) {
  return (
    <div className="stage" role="img" aria-label="Particles in a box, seen in three dimensions">
      <Canvas camera={{ position: [0, 0, 2.5], fov: 42 }} dpr={[1, 2]}>
        <ambientLight intensity={1.3} />
        <directionalLight position={[2, 3, 4]} intensity={2.2} />
        <Particles points={points} theme={theme} turning={turning} />
      </Canvas>
    </div>
  );
}
