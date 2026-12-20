use std::{
    path::PathBuf,
    sync::atomic::{AtomicI32, AtomicU32},
    thread,
    time::Instant,
};

use futures::FutureExt;

use super::*;
use crate::table::for_ce;

/// Where CE writes in this test's process.
static NUMBER: AtomicI32 = AtomicI32::new(5);
static FLOAT: AtomicU32 = AtomicU32::new(0);

/// Ours: this process's two values (the first with set, increase and decrease hotkeys), a hook that allocates the
/// value under it, a hook whose code is nowhere, and two groups that switch their hooks along: one fine, one not.
pub(crate) fn own_table(number: &AtomicI32, float: &AtomicU32) -> ForCe {
    let (number, float) = (number.as_ptr() as usize, float.as_ptr() as usize);
    let hotkey = |action: &str, value: u32, id: u32| {
        format!(
            "<Hotkey><Action>{action}</Action><Keys><Key>17</Key><Key>{}</Key></Keys><Value>{value}</Value><ID>{id}</ID></Hotkey>",
            112 + id
        )
    };
    let hotkeys = [hotkey("Set Value", 7, 0), hotkey("Increase Value", 2, 1), hotkey("Decrease Value", 1, 2)].concat();
    for_ce(&format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<CheatTable CheatEngineTableVersion="45">
  <CheatEntries>
    <CheatEntry><ID>10</ID><Description>"Number"</Description><VariableType>4 Bytes</VariableType><Address>{number:X}</Address><Hotkeys>{hotkeys}</Hotkeys></CheatEntry>
    <CheatEntry><ID>11</ID><Description>"Float"</Description><VariableType>Float</VariableType><Address>{float:X}</Address></CheatEntry>
    <CheatEntry>
      <ID>20</ID><Description>"Hook"</Description><VariableType>Auto Assembler Script</VariableType>
      <AssemblerScript>[ENABLE]
alloc(impulsetest,4)
registersymbol(impulsetest)
impulsetest:
dd 0
[DISABLE]
unregistersymbol(impulsetest)
dealloc(impulsetest)
</AssemblerScript>
      <CheatEntries>
        <CheatEntry><ID>21</ID><Description>"Hooked"</Description><VariableType>4 Bytes</VariableType><Address>impulsetest</Address></CheatEntry>
      </CheatEntries>
    </CheatEntry>
    <CheatEntry>
      <ID>30</ID><Description>"Missing"</Description><VariableType>Auto Assembler Script</VariableType>
      <AssemblerScript>[ENABLE]
aobscanmodule(impulsenothere,$process,DE AD BE EF 13 37 C0 DE 99 88 77 66)
registersymbol(impulsenothere)
[DISABLE]
unregistersymbol(impulsenothere)
</AssemblerScript>
    </CheatEntry>
    <CheatEntry>
      <ID>40</ID><Description>"Group"</Description><Options moActivateChildrenAsWell="1"/><GroupHeader>1</GroupHeader>
      <CheatEntries>
        <CheatEntry>
          <ID>41</ID><Description>"Grouped"</Description><VariableType>Auto Assembler Script</VariableType>
          <AssemblerScript>[ENABLE]
alloc(impulsegroup,4)
registersymbol(impulsegroup)
impulsegroup:
dd 0
[DISABLE]
unregistersymbol(impulsegroup)
dealloc(impulsegroup)
</AssemblerScript>
          <CheatEntries>
            <CheatEntry><ID>42</ID><Description>"In group"</Description><VariableType>4 Bytes</VariableType><Address>impulsegroup</Address></CheatEntry>
          </CheatEntries>
        </CheatEntry>
      </CheatEntries>
    </CheatEntry>
    <CheatEntry>
      <ID>50</ID><Description>"Broken group"</Description><Options moActivateChildrenAsWell="1"/><GroupHeader>1</GroupHeader>
      <CheatEntries>
        <CheatEntry>
          <ID>51</ID><Description>"Missing too"</Description><VariableType>Auto Assembler Script</VariableType>
          <AssemblerScript>[ENABLE]
aobscanmodule(impulsenothere2,$process,DE AD BE EF 13 37 C0 DE 99 88 77 66)
registersymbol(impulsenothere2)
[DISABLE]
unregistersymbol(impulsenothere2)
</AssemblerScript>
        </CheatEntry>
      </CheatEntries>
    </CheatEntry>
  </CheatEntries>
</CheatTable>
"#
    ), false)
    .unwrap()
}

/// As `a_table_loads_without_a_game_in_two_engines_at_once`; CE opens this test's process.
#[test]
#[ignore = "starts Cheat Engine"]
fn a_table_sets_this_process_and_ends_switched_off() {
    let folder = PathBuf::from(env::var("IMPULSE_CE").expect("IMPULSE_CE: a CE folder of ours"));
    let float = || f32::from_bits(FLOAT.load(Ordering::SeqCst));
    async_io::block_on(async {
        let engine = Engine::start(&folder, None).await.unwrap();
        engine.open(process::id()).await.unwrap();
        engine.load(own_table(&NUMBER, &FLOAT)).await.unwrap();

        assert!(engine.write(10, Write::Text("42")).await.unwrap());
        assert!(engine.write(11, Write::Number(1.5)).await.unwrap());
        assert_eq!((NUMBER.load(Ordering::SeqCst), float()), (42, 1.5));
        engine.hotkey(10, 0).await.unwrap();
        assert_eq!(NUMBER.load(Ordering::SeqCst), 7, "a hotkey CE ignores still runs when asked");
        engine.hotkey(10, 1).await.unwrap();
        engine.hotkey(10, 2).await.unwrap();
        assert_eq!(NUMBER.load(Ordering::SeqCst), 8, "steps from the value in the process");

        assert!(!engine.write(21, Write::Text("3")).await.unwrap(), "no address before its hook");
        engine.switch(20, true).await.unwrap();
        assert!(engine.write(21, Write::Text("3")).await.unwrap());

        let started = Instant::now();
        let missing = engine.switch(30, true).await.unwrap_err();
        println!("a missing hook: {missing:#} in {:?}", started.elapsed());

        // A group is one toggle: its hooks come on with it or it fails, and go off with it though CE would leave them.
        engine.switch(40, true).await.unwrap();
        assert!(engine.write(42, Write::Text("1")).await.unwrap(), "its hook on along");
        engine.switch(40, false).await.unwrap();
        assert!(!engine.write(42, Write::Text("1")).await.unwrap(), "and off along");
        let broken = engine.switch(50, true).await.unwrap_err();
        assert!(format!("{broken:#}").contains("Missing too"), "{broken:#}");

        // Given up midway, a write still lands; its answer is read before the next request's.
        assert!(engine.write(10, Write::Text("9")).now_or_never().is_none());
        engine.switch(10, true).await.unwrap();
        NUMBER.store(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(NUMBER.load(Ordering::SeqCst), 9, "frozen");

        engine.stop().await.unwrap();
        NUMBER.store(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(NUMBER.load(Ordering::SeqCst), 1, "unfrozen by the stop");
        assert!(engine.write(10, Write::Number(2.)).await.is_err(), "nothing after the stop");
        engine.stop().await.unwrap();
    });
}

/// Ours, written for the test: a group that switches its children, a hook with hotkeys, a value with a list, a script
/// with Lua, and the table's own script, which would add a record if CE ran it.
pub(crate) const TABLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<CheatTable CheatEngineTableVersion="999">
  <CheatEntries>
    <CheatEntry>
      <ID>1</ID>
      <Description>"Player"</Description>
      <Options moActivateChildrenAsWell="1" moDeactivateChildrenAsWell="1"/>
      <GroupHeader>1</GroupHeader>
      <CheatEntries>
        <CheatEntry>
          <ID>2</ID>
          <Description>"God mode"</Description>
          <VariableType>Auto Assembler Script</VariableType>
          <AssemblerScript>[ENABLE]
[DISABLE]
</AssemblerScript>
          <Hotkeys>
            <Hotkey>
              <Action>Toggle Activation</Action>
              <Keys><Key>16</Key><Key>49</Key></Keys>
              <ID>0</ID>
            </Hotkey>
          </Hotkeys>
          <CheatEntries>
            <CheatEntry>
              <ID>3</ID>
              <Description>"Speed"</Description>
              <ShowAsSigned>1</ShowAsSigned>
              <VariableType>4 Bytes</VariableType>
              <Address>speed</Address>
              <DropDownList DescriptionOnly="1" DisplayValueAsItem="1">1:Normal
2:Fast
</DropDownList>
              <Hotkeys>
                <Hotkey>
                  <Action>Set Value</Action>
                  <Keys><Key>104</Key></Keys>
                  <Value>2</Value>
                  <ID>4</ID>
                  <Description>Go fast</Description>
                </Hotkey>
              </Hotkeys>
            </CheatEntry>
          </CheatEntries>
        </CheatEntry>
      </CheatEntries>
    </CheatEntry>
    <CheatEntry>
      <ID>5</ID>
      <Description>"Compact view"</Description>
      <VariableType>Auto Assembler Script</VariableType>
      <AssemblerScript>{$lua}
if syntaxcheck then return end
[ENABLE]
[DISABLE]
</AssemblerScript>
      <Hotkeys>
        <Hotkey>
          <Action>Toggle Activation</Action>
          <Keys/>
          <ID>0</ID>
        </Hotkey>
      </Hotkeys>
    </CheatEntry>
  </CheatEntries>
  <LuaScript>getAddressList().createMemoryRecord().Description = "the table's Lua ran"
</LuaScript>
</CheatTable>
"#;

/// Needs our copy of a CE install (7.7) in `IMPULSE_CE`, its `autorun` free of CE's own scripts (`ceshare.lua` asks a
/// question no one sees).
#[test]
#[ignore = "starts Cheat Engine"]
fn a_table_loads_without_a_game_in_two_engines_at_once() {
    let folder = PathBuf::from(env::var("IMPULSE_CE").expect("IMPULSE_CE: a CE folder of ours"));
    async_io::block_on(async {
        let (first, second) = future::join(Engine::start(&folder, None), Engine::start(&folder, None)).await;
        let (first, second) = (first.unwrap(), second.unwrap());
        let records = first.load(for_ce(TABLE, false).unwrap()).await.unwrap();
        assert_eq!(second.load(for_ce(TABLE, false).unwrap()).await.unwrap().len(), records.len(), "a second CE runs beside the first");

        let names: Vec<&str> = records.iter().map(|record| record.name.as_str()).collect();
        assert_eq!(names, ["Player", "God mode", "Speed", "Compact view"], "the table's own Lua never ran");
        let [player, god, speed, compact] = &records[..] else { unreachable!() };
        assert!(player.group && player.hook && player.switches && !player.hides && player.parent.is_none());
        assert_eq!((god.kind.as_str(), god.parent, god.hook, god.switches), ("vtAutoAssembler", Some(1), true, false));
        assert_eq!((god.hotkeys[0].action.as_str(), &god.hotkeys[0].keys[..]), ("mrhToggleActivation", &[16, 49][..]));
        assert_eq!((speed.kind.as_str(), speed.parent, speed.signed), ("vtDword", Some(2), true));
        let choices: Vec<(&str, &str)> = speed.choices.iter().map(|choice| (choice.value.as_str(), choice.name.as_str())).collect();
        assert_eq!(choices, [("1", "Normal"), ("2", "Fast")]);
        let hotkey = &speed.hotkeys[0];
        assert_eq!((hotkey.id, hotkey.action.as_str(), hotkey.value.as_str(), hotkey.name.as_str()), (4, "mrhSetValue", "2", "Go fast"));
        assert!(compact.lua && !god.lua);
        assert!(compact.hotkeys.iter().all(|hotkey| hotkey.keys.is_empty()), "an unbound hotkey has no keys");
    });
}

/// As `a_table_loads_without_a_game_in_two_engines_at_once`; CE opens this test's process. CE writes a text past the
/// record's size, reads a byte array in decimal unless it shows hex and a binary in decimal: `run::text` keeps to that.
#[test]
#[ignore = "starts Cheat Engine"]
fn texts_bytes_bits_a_start_script_and_a_press_run_in_ce() {
    use std::sync::atomic::{AtomicU8, AtomicU16};

    use crate::engine::Custom;
    static NAME: [AtomicU8; 32] = [const { AtomicU8::new(b'x') }; 32];
    static WIDE: [AtomicU16; 16] = [const { AtomicU16::new(0x78) }; 16];
    static BYTES: [AtomicU8; 8] = [const { AtomicU8::new(0x11) }; 8];
    static BITS: AtomicU32 = AtomicU32::new(0);
    static HALF: AtomicU32 = AtomicU32::new(10);
    static PRESSES: AtomicU32 = AtomicU32::new(0);
    let at = |p: *const u8| p as usize;
    let (name, wide, bytes) = (at(NAME.as_ptr().cast()), at(WIDE.as_ptr().cast()), at(BYTES.as_ptr().cast()));
    let (bits, half, presses) = (at(BITS.as_ptr().cast()), at(HALF.as_ptr().cast()), at(PRESSES.as_ptr().cast()));
    let table = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<CheatTable CheatEngineTableVersion="45">
  <CheatEntries>
    <CheatEntry><ID>60</ID><Description>"Name"</Description><VariableType>String</VariableType><Length>16</Length><Unicode>0</Unicode><CodePage>0</CodePage><ZeroTerminate>1</ZeroTerminate><Address>{name:X}</Address></CheatEntry>
    <CheatEntry><ID>61</ID><Description>"Wide"</Description><VariableType>String</VariableType><Length>8</Length><Unicode>1</Unicode><CodePage>0</CodePage><ZeroTerminate>1</ZeroTerminate><Address>{wide:X}</Address></CheatEntry>
    <CheatEntry><ID>62</ID><Description>"Bytes"</Description><VariableType>Array of byte</VariableType><ByteLength>4</ByteLength><Address>{bytes:X}</Address></CheatEntry>
    <CheatEntry><ID>67</ID><Description>"Hex bytes"</Description><ShowAsHex>1</ShowAsHex><VariableType>Array of byte</VariableType><ByteLength>4</ByteLength><Address>{bytes:X}+4</Address></CheatEntry>
    <CheatEntry><ID>63</ID><Description>"Bits"</Description><VariableType>Binary</VariableType><BitStart>3</BitStart><BitLength>4</BitLength><ShowAsBinary>1</ShowAsBinary><Address>{bits:X}</Address></CheatEntry>
    <CheatEntry><ID>64</ID><Description>"Half"</Description><VariableType>Custom</VariableType><CustomType>ImpulseHalf</CustomType><Address>{half:X}</Address></CheatEntry>
    <CheatEntry><ID>65</ID><Description>"Root"</Description><VariableType>Auto Assembler Script</VariableType><AssemblerScript>[ENABLE]
{{$lua}}
if syntaxcheck then return end
if impulseRoot() ~= 7 then error("no root") end
{{$asm}}
[DISABLE]
</AssemblerScript></CheatEntry>
    <CheatEntry><ID>66</ID><Description>"Once"</Description><VariableType>Auto Assembler Script</VariableType><AssemblerScript>[ENABLE]
{{$lua}}
if not syntaxcheck then
  writeInteger({presses:#X}, readInteger({presses:#X}) + 1)
  synchronize(createTimer, 300, memrec.setActive, false)
end
{{$asm}}
[DISABLE]
</AssemblerScript></CheatEntry>
  </CheatEntries>
  <LuaScript>function impulseRoot() return 7 end
registerCustomTypeLua("ImpulseHalf", 4, function(b1, b2, b3, b4) return byteTableToDword({{b1, b2, b3, b4}}) / 2 end,
  function(v) return dwordToByteTable(math.floor(v * 2)) end, true)
</LuaScript>
</CheatTable>
"#
    );
    let folder = PathBuf::from(env::var("IMPULSE_CE").expect("IMPULSE_CE: a CE folder of ours"));
    let bytes_now = || BYTES.iter().map(|b| b.load(Ordering::SeqCst)).collect::<Vec<u8>>();
    async_io::block_on(async {
        let engine = Engine::start(&folder, None).await.unwrap();
        engine.open(process::id()).await.unwrap();
        let records = engine.load(for_ce(&table, true).unwrap()).await.unwrap();
        let record = |id| records.iter().find(|record| record.id == id).unwrap();
        assert_eq!((record(60).size, record(60).unicode, record(61).size, record(61).unicode), (Some(16), false, Some(8), true));
        assert_eq!((record(62).kind.as_str(), record(62).size, record(63).size), ("vtByteArray", Some(4), Some(4)));
        assert_eq!((record(64).custom, record(66).once, record(65).once), (Some(Custom::Float), true, false), "the start script's type");
        engine.switch(65, true).await.expect("a record calls the start script's function");

        assert!(engine.write(60, Write::Text("1+1")).await.unwrap());
        assert_eq!(&NAME.iter().take(4).map(|b| b.load(Ordering::SeqCst)).collect::<Vec<u8>>(), b"1+1\0", "as typed, no Lua");
        assert!(engine.write(62, Write::Text("144 144")).await.unwrap());
        assert!(engine.write(67, Write::Text("90 90")).await.unwrap());
        assert_eq!(bytes_now(), [0x90, 0x90, 0x11, 0x11, 0x90, 0x90, 0x11, 0x11]);
        assert!(engine.write(63, Write::Text("10")).await.unwrap());
        assert!(engine.write(64, Write::Number(3.5)).await.unwrap());
        assert_eq!((BITS.load(Ordering::SeqCst), HALF.load(Ordering::SeqCst)), (10 << 3, 7));
        let values = engine.values(&[63, 64]).await.unwrap().unwrap();
        assert_eq!((values[&63], values[&64]), (10., 3.5));

        engine.press(66).await.unwrap();
        engine.press(66).await.unwrap();
        assert_eq!(PRESSES.load(Ordering::SeqCst), 2, "a press while still on runs again");
        thread::sleep(Duration::from_millis(700));
        engine.press(66).await.unwrap();
        assert_eq!(PRESSES.load(Ordering::SeqCst), 3, "and once it switched itself off");
        engine.stop().await.unwrap();
    });
}
