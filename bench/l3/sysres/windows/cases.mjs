export default async function cases(load, add) {
  const primary = 'luid_0x0_0xaB';
  const secondary = 'LUID_0XFFFFFFFF_0XFFFFFFFF';
  const cards = 'D;171;4318;8589934592; RTX; Dev Kit \r\n  D;-1;4098;4294967296;라데온 테스트\r\n';
  const engine = (pid, key, unit, value, type='3D') =>
    `E;pid_${pid}_${key}_phys_0_eng_${unit}_engtype_${type};${value}`;
  const mixed = [
    'P;pid_924_luid_0x0_0x7_phys_0;3.5',
    'M;luid_0x0_0x7_phys_0;128',
    engine(10,primary,0,44.15),
    engine(20,primary,0,7),
    engine(10,primary,1,46,'Copy'),
    engine(10,secondary,0,78),
    engine(10,secondary,0,25),
    `M;${primary}_phys_0;4096`,
    `M;${primary}_phys_1;123`,
    `P;pid_10_${primary}_phys_0;20`,
    `P;pid_10_${secondary}_phys_1;30`,
    `M;${secondary}_phys_0;50`,
  ].join('\r\n');
  const examples = [
    ['mixed',mixed,cards],
    ['skip-nvidia',mixed,cards,true],
    ['failed-counters',null,cards],
    ['failed-inventory',mixed,null],
    ['empty','',''],
    ['no-adapters',`P;pid_7_${primary}_phys_0;22`,cards],
    ['only-memory',`M;${primary};0\nP;pid_8_${primary};3.5`,cards],
    ['legacy-types',[
      `E;pid_77_${primary}_engtype_3D;2.5`,
      `E;PID_77_${primary}_ENGTYPE_3d;4.75`,
      `E;${primary}_engtype_Compute;7`,
      `E;pid_23_${secondary}_engtype_Compute;-12`,
    ].join('\n'),cards],
    ['bad-columns',[
      'line', 'D;90;0;7;Abc', 'M;luid_0x8_0xfg;3','M;luid_0x0_0x123456789;3',
      'M;luid_0x0_0x;4','M;luid_0x0_0x1;2,345', 'P;luid_0x0_0x1;1',
      `E;pid_8_${primary}_phys_1_eng_2;100`, `M;${primary};NaN`,
      `M;${primary};Infinity`, `M;${primary}`, `M;${primary};0`,
    ].join('\n'),'D;bad;0;3;ignored\nD;;0;4;ignored\nD;171;0;-1;  '],
    ['large-luid','M;luid_0x80000000_0x0;123\nM;luid_0x1_0x2;42',
      'D;-9223372036854775808;1;1;Minimum\nD;4294967298;2;2;High word'],
    ['replace-device',engine(47,primary,1,2),cards+'D;171;123;0;New name',true],
    ['unknown-adapter',engine(5,primary,0,28),'D;7;0;4;Other'],
  ];
  for (const [name, usage, inventory, skipNvidia = false] of examples) {
    const input = {usage,inventory,skipNvidia};
    const api = load('gpu-windows',{platform:'win32',stubs:{
      './hardware':load('hardware'),
      '../windows-system':{systemPowerShellPath:()=>'powershell.exe'},
      './exec':{POWERSHELL_TIMEOUT_MS:8000,runCommand:async (_file,args)=>{
        const script = args.at(-1);
        if (script.includes('GPUPerformanceCounters_GPUEngine')) return input.usage;
        if (script.includes('AdapterLuid')) return input.inventory;
        throw new Error('Unrecognized Windows GPU command');
      }},
    }});
    add(name,input,{gpus:await api.readWindowsGpus(skipNvidia),apps:await api.readWindowsGpuApps()});
  }
}
