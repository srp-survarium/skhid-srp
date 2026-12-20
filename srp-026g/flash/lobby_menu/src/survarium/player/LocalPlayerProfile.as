package survarium.player
{
   import survarium.constants.QuickSlotSize;
   import survarium.item.ItemNames;
   import fl.transitions.easing.Strong;
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.TimerEvent;
   import flash.external.*;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.Timer;
   import flash.utils.getTimer;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ComponentEvent;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.motion.Tween;
   import survarium.Util;
   import survarium.controls.Message;
   import survarium.controls.Transient;
   import survarium.controls.PlayerProfileBase;
   import survarium.controls.PlayerInfo;
   import survarium.upgrade.UpgradeWindow;
   import survarium.data.ItemData;
   import survarium.data.Guesses;
   import survarium.item.RerollPreview;
   import survarium.item.ArmourSet;
   import survarium.data.Relocation;
   import survarium.data.LocalizationData;
   import survarium.interfaces.IAmmoShare;
   import survarium.interfaces.IInventoryItemFactory;
   import survarium.interfaces.IItemFactory;
   import survarium.interfaces.ILocalPaperDoll;
   import survarium.paperdoll.PaperDollBase;
   import survarium.paperdoll.QuickOrder;
   import survarium.interfaces.ILocalPlayerProfile;
   import survarium.constants.AmmoView;
   import survarium.constants.ItemPlace;
   import survarium.constants.ProfileSlot;
   import survarium.item.ModificationRolls;
   import survarium.constants.SuperCategory;
   import survarium.constants.UiSound;
   import survarium.char.SkillBuilds;
   import survarium.rooms.RoomsLook;
   import survarium.rooms.RoomsWindow;
   import survarium.range.RangeSandbox;
   
   public class LocalPlayerProfile extends PlayerProfileBase implements ILocalPlayerProfile
   {
      
      public var labelText:TextField;
      
      public var btnShowAmmo:Button;
      
      public var playerWeight:MovieClip;
      
      public var glassSprite:MovieClip;
      
      // The Autobuy and auto-repair boxes: both gone (no wear since
      // 2026-10-23; autobuy always on, with no setting, since 2026-11-10:
      // the owner).
      // The original movie's graphics still place them at the start of
      // the weight's row, so their fields stay and init hides them; the
      // regeneration's box has their place (WeightIndicator).
      public var checkbox_autobuy:Button;
      
      public var checkbox_autorepair:Button;
      
      public var ammoContainer:MovieClip;
      
      private var _weightIndicator:WeightIndicator;
      // The nearest set's badge beside the helmet. Its tooltip previews the pieces and bonus.
      private var _setBonus:KitSetBonus;

      private var _weightC:Number = 0;
      
      private var _weightM:Number = 0;
      
      // The exe's weight effects, before the kit's items are added to the speed.
      private var _weightEffects:WeightEffects;
      
      private var _relocateFunctionRef:Function;
      
      private var _ammo_share:IAmmoShare;
      
      private var _tween:Tween;
      
      private var _playerPaperDoll:ILocalPaperDoll;
      
      private var _playerInventory:IInventoryItemFactory;
      
      protected var _unresolvedItems:Array = new Array();
      
      protected var _convertedItems:Array;
      // Kit presets (presets.md, the owner's of 2026-10-23): five sets of the
      // three kits, one active. The panel's title is the switcher: it names
      // the active preset ("Loadout 2 · Lvl. 3": players see "Loadout"),
      // and a press on it opens the
      // five under it; a press on one chooses it. The active one is the kits:
      // choosing another puts it on, and every change of the kits is the
      // active one's (the server's). srp's wire: the ranking request at
      // PRESETS_FIRST and on (lobby.md 2.16.4), answered with the list,
      // `P2;L;<done>;<preset>;<active>;<blocks>;<minutes>`, a row `<preset>;<saved>;<level>`
      // each (level -1: none of its kits can play), then the items the
      // presets use, `U;<item id>:<presets>,...` (bit n - 1: preset n), which
      // a sale asks about (MessageAskSell).
      public static var me:LocalPlayerProfile;
      
      private static const PRESETS_FIRST:int = 2090000000;
      
      private static const PRESETS_LAST:int = PRESETS_FIRST + 99;
      
      private static const PRESET_CHOOSE:int = PRESETS_FIRST + 10;

      // A kit's perk slot taken or declined (+ kit x 10 + perk x 2 + state), and the list's row
      // of them.
      private static const PERK_BASE:int = PRESETS_FIRST + 20;

      private static const PERKS_ROW:String = "K;";

      // A kit's quick keys set (+ kit x QUICK_KEYS_KIT + QuickOrder.code; quick-slots.md), and the
      // list's row of them, `Q;<kit id>:<code>,...`.
      private static const QUICK_KEYS_BASE:int = 2098000000;

      private static const QUICK_KEYS_KIT:int = 7529536;

      private static const QUICK_KEYS_ROW:String = "Q;";

      // The active loadout's skill build chosen (+ build, 1 to 5; skill-loadouts.md), and the list's
      // rows of each build's icon and ranks, `S;<build>;<icon>;<skill>.<points>,...` (SkillBuilds).
      private static const SKILL_BUILD_BASE:int = PRESETS_FIRST + 50;

      private static const SKILL_BUILD_ROW:String = "S;";

      // A row of the ranks a build bought with armour sets' skill points, and the row of the active
      // loadout's set skill points (set-skill-points.md): SkillBuilds reads them with the builds'.
      private static const SET_RANKS_ROW:String = "T;";

      private static const SET_POINTS_ROW:String = "P;";

      // A build named by a skill's icon (+ build x 1000 + skill, build 1 to 5; skill 0: none).
      private static const SKILL_ICON_BASE:int = 2090100000;

      // What the list's header says of a perk switch it answers: set, refused.
      private static const PERK_SET:int = 3;

      private static const PERK_REFUSED:int = 4;
      
      private static const PRESET_COUNT:int = 5;
      
      // What the list's header says was done: chosen, refused.
      private static const PRESET_CHOSEN:int = 1;
      
      private static const PRESET_REFUSED:int = 2;

      // The lobby's actions shown at once (lobby-prediction.md): a move of an item that is no
      // stack, a buy, a sale. What is shown is the server's state with every guess not yet
      // answered made again on it (Guesses). Right after a guessed request the panel asks at
      // ACTION_MARK; the server takes requests in the order sent, so its answer, `K1;1`, comes
      // after what it pushed for the request (or its refusal), and the oldest guess goes. `K1;0`,
      // after every sign-in: marks of an earlier link are never answered, all guesses go.
      private static const ACTION_MARK:int = 2097500000;

      // The kit, the inventory and the silver: the server's and the guesses.
      private var _guesses:Guesses = new Guesses();

      // The kit drawn last (kitContent): the same kit again, a guess's or the server's, draws
      // nothing (lobby-prediction.md, "A kit change draws what differs").
      private var _kitDrawn:String = "";

      // Each slot's item as the paper doll was given it, by the kit's slot. An item given again
      // is the same object while it shows the same (its stamp, its count, its lock), and the paper
      // doll draws a cell again only for another object. `_slotItemsBefore`: the drawn kit's,
      // while the next one is made.
      private var _slotItems:Object = {};

      private var _slotItemsBefore:Object = {};

      // The inventory drawn last (its entries as the exe gave them, with the guesses made on them):
      // the same again is not drawn again (lobby-prediction.md, "One item, one item's work").
      private var _inventoryShown:Array = null;

      // Set by the root: a panel's lock undone (set_ui_element_lock_state(element, false)), and the
      // silver drawn (LobbyMenu.showMoney). The exe locks the panel a request comes from until the
      // server's answer; a guessed request is shown already, so its panel stays usable.
      public var unlockElement:Function;

      public var showMoney:Function;

      public var showSync:Function;

      public var inventoryDrawn:Function;

      public var resetRerollWindow:Function;

      // A reroll or donor upgrade sent (through itemCall, just before): shown at once, held with
      // its call when that names an item bought by guess.
      public static function rerollSent(cost:uint,item:uint,donor:uint,modifier:Object) : void
      {
         if(me != null)
         {
            var roll:Object = {kind:Guesses.REROLL,cost:cost,rollItem:item,donor:donor,modifier:modifier};
            var step:int = me._guesses.guess(roll);
            if(step == Guesses.ASK)
            {
               me.asked(roll);
            }
            else if(step == Guesses.HOLD)
            {
               me.drawParts(Guesses.parts(roll),false);
            }
            else
            {
               RerollPreview.confirmed(item);
            }
         }
      }

      // The exe's calls (the checks' harness gives its own: outside the game they throw).
      public static var exe:Function = ExternalInterface.call;

      // The exe's calls that name the account's items, and which of their arguments are item ids.
      // Each goes out through itemCall only (scripts/lobby-prediction/check.sh fails on one made
      // elsewhere), so no id the movie guessed reaches the server (lobby-prediction.md). The
      // others that name items are this class's own: relocate_item (the panel's relocate
      // function, predictMove) and the sale (sell); the ammo panel's apply_profile_items names a
      // stack bought by guess as item 0 (AmmoShareLite).
      private static const ITEM_ARGS:Object = {
         use_drop_card:[1],
         sell_ok_clicked:[0],
         start_item_upgrade:[0],
         exit_item_upgrade:[0],
         item_reroll_opened:[0],
         reroll_item_modifier:[0],
         modifier_choosed:[0],
         craft_item:[0,1],
         drop_upgrade_item:[0,1],
         relocate_upgrade_item:[0,1],
         srp_set_upgrade_value:[0,1],
         srp_set_reticle:[0],
         srp_switch_form:[0],
         srp_rename_item:[0],
         start_decal_edit:[0,1],
         accept_decal_edit:[0,1],
         cancel_decal_edit:[0,1]
      };

      // The exe's call `name` (one of ITEM_ARGS) with `args`: sent now with the server's ids,
      // held until the buy of an item it names (bought by guess) is answered and then sent with
      // the server's id, or never sent when that buy made no item or a reset dropped it.
      public static function itemCall(name:String, ... args) : void
      {
         sendItemCall(name,args,null);
      }

      // itemCall for a caller that waits for its call: `told(step)` says what became of it,
      // Guesses.ASK just before it goes out (now, or at its buy's answer), Guesses.DROP when it
      // never will (now, or at that answer or a reset). Nothing is told while it is held.
      public static function itemCallTold(told:Function, name:String, ... args) : void
      {
         sendItemCall(name,args,told);
      }

      // While the shooting range's sandbox is open (RangeSandbox.refuses) no item call goes out:
      // each is dropped (its caller told so), as is a kit's move or a sale.
      private static function sendItemCall(name:String, args:Array, told:Function) : void
      {
         var at:Array = ITEM_ARGS[name];
         if(at == null)
         {
            throw new Error("itemCall: " + name + " is not in ITEM_ARGS");
         }
         if(RangeSandbox.refuses(name,args))
         {
            dropCall({kind:Guesses.CALL,name:name,args:args,at:at,told:told});
            return;
         }
         var made:Object = {kind:Guesses.CALL,name:name,args:args,at:at,told:told};
         var step:int = me == null ? Guesses.ASK : me._guesses.guess(made);
         if(step == Guesses.ASK)
         {
            sendCall(made);
         }
         else if(step == Guesses.HOLD)
         {
            me.drawParts(0,false);
         }
         else
         {
            dropCall(made);
         }
      }

      private static function sendCall(made:Object) : void
      {
         if(made.told != null)
         {
            made.told(Guesses.ASK);
         }
         exe.apply(null,[made.name].concat(made.args));
      }

      private static function dropCall(made:Object) : void
      {
         trace("itemCall: dropped",made.name,made.args);
         if(made.told != null)
         {
            made.told(Guesses.DROP);
         }
      }

      // The title bar (the timeline's header, 570 x 31 at 5, 5) and the
      // caret drawn after the title's text.
      private static const TITLE_X:Number = 5;
      
      private static const TITLE_Y:Number = 5;
      
      private static const TITLE_W:Number = 570;
      
      private static const TITLE_H:Number = 31;
      
      private static const CARET_W:Number = 12;
      
      private static const CARET_H:Number = 7;
      
      private static const CARET_GAP:Number = 10;
      
      // The title's text (the owner's of 2026-10-23: bigger): 24 px, the
      // panel's stock title 22; still one line in the bar. Its field is
      // the bar's width less the caret's room each side, so the longest
      // title of the supported languages ("Loadout 3 · nicht spielbar") fits,
      // and set 1 px higher so the larger text stays centred in the bar.
      private static const TITLE_SIZE:int = 24;
      
      private static const TITLE_TEXT_W:Number = TITLE_W - 2 * (CARET_GAP + CARET_W + 12);
      
      private static const TITLE_TEXT_Y:Number = 6;
      
      private static const TITLE_TEXT_H:Number = 34;
      
      // The open list under the title: five rows of ROW_H, their text
      // ROW_SIZE px (the stock option rows': 24 and 14), in the look of the
      // lobby's lists: the game's dropdown backdrop (near black, a faint
      // frame), a line between rows, the active row as the rooms list's
      // selected room (gold-tinted, a gold bar at its left), the name left
      // and the level or state right, then the icon of its skill build at
      // ROW_ICON px in a column of its own (the skills window's build tab's,
      // SkillBuilds.buildIcon; empty for a build with no ranks). Hover and
      // press lighten a row, and the title, alike.
      private static const ROW_H:Number = 36;
      
      private static const ROW_SIZE:int = 19;
      
      private static const ROW_PAD:Number = 16;
      
      private static const ROW_ICON:Number = 28;
      
      private static const ROW_ICON_GAP:Number = 8;
      
      private static const HOVER_ALPHA:Number = 0.06;
      
      private static const PRESS_ALPHA:Number = 0.11;

      // A row's rename icon (item-names.md): the profiles' own (BtnRenameProfile), as an owned
      // weapon's tile has it, RENAME_GAP after the name, at most RENAME_H high; half seen, whole
      // while its row is pointed at. A click on it renames the loadout, one elsewhere on the row
      // chooses it.
      private static const RENAME_GAP:Number = 10;

      private static const RENAME_H:Number = 21;
      
      // A choice shown before the server's answer, at most this long (ms).
      private static const PRESET_PENDING_MS:int = 5000;
      
      // The title bar's press area and its hover / open look (below the
      // title's text), the caret, and the open list (null: closed) with its
      // rows, the row under the pointer and the one pressed (-1: none).
      private var _presetTitle:Sprite;
      
      private var _presetGlow:Shape;
      
      private var _presetCaret:Shape;
      
      private var _presetList:Sprite;
      
      private var _presetRows:Array = [];
      
      private var _presetRowOver:int = -1;
      
      private var _presetRowDown:int = -1;
      
      private var _presetHover:Boolean = false;
      
      // The title's font (the timeline's), for the rows.
      private var _presetFont:String = null;
      
      private var _presetBold:Object = null;
      
      // The title's text field as the timeline placed it: its x and centre.
      private var _titleX:Number = 0;
      
      private var _titleCentre:Number = 0;
      
      // {known, saved, level} a preset, preset 1 first; the active one (0
      // the first), as the server last said; whether it said it yet.
      private var _presets:Array = [];
      
      private var _presetAt:int = 0;
      
      private var _presetsSeen:Boolean = false;
      
      // A preset chosen and not answered yet (-1: none): the title names it.
      private var _presetPending:int = -1;
      
      private var _presetPendingAt:int = 0;
      
      private var _presetsAskedAt:int = -100000;
      
      // Item id -> the presets that use it (bit n - 1: preset n), as shown: the server's, with
      // the kit shown as it is shown now (showUses).
      private var _presetUses:Object = {};

      // Item id -> the list's number of it, as the server last said (its U rows): the presets
      // that use it (bits 0 to 4) and the kits that hold it (bit USES_KITS + k: the account's
      // k-th kit, the K row's order).
      private var _usesServer:Object = {};

      private static const USES_KITS:int = 5;

      private static const USES_PRESETS:int = (1 << USES_KITS) - 1;

      // The `K` row: [kit id, [PerkSlotMark state a perk]] a kit, the account's kits in order.
      private var _perks:Array = [];

      // srp's `Q` row: [kit id, QuickOrder] the account's kits in order.
      private var _quickKeys:Array = [];

      // A perk switch of the kit shown, while srp answers it: the kit's account held until its
      // answer, both drawn at once (PerkSwitch).
      private var _perkSwitch:PerkSwitch;

      private var _perkWait:Timer;
      
      // Asks again every 2 s until the first list comes: the first asks go
      // out while the movie loads, before the game takes them
      // ("ExternalInterface.call - handler is not installed"), and are lost;
      // the title is the panel's name until a list comes.
      private var _presetsRetry:Timer;
      
      // The ask waiting for the end of the 2 s window (null: none).
      private var _presetsLater:Timer;
      
      // Why no room may be entered now (the list's `<blocks>`, the server's
      // rule for the rooms' entries; presets.md's table of the reasons):
      // Play and Join greyed by it, its reasons in their tip. 0 (none) until
      // a list says. The minutes to a planned maintenance (-1: none), and
      // the list asked again every minute while one is planned.
      private var _blocks:int = 0;
      
      // Whether the reasons are known: a list came, or none in
      // REASONS_FALLBACK_MS (then the server's doors alone decide). Until
      // then Play and the rooms' entries are greyed, with no tip (the
      // owner's of 2026-10-23: a quick click at the start went through).
      private static const REASONS_FALLBACK_MS:int = 10000;
      
      private var _reasonsKnown:Boolean = false;
      
      private var _reasonsFallback:Timer;
      
      private var _maintenanceMinutes:int = -1;
      
      private var _maintenanceWatch:Timer;
      
      // The kits locked (as the paper doll and the ammo button): no preset
      // chosen.
      private var _presetsLocked:Boolean = false;

      // The kits locked (waiting for a match, in one): no part goes on or off a weapon either
      // (UpgradeWindow.inTheWay; the server's busy_body_fit).
      public static function get kitsLocked() : Boolean
      {
         return me != null && me._presetsLocked;
      }
      
      public function LocalPlayerProfile()
      {
         super();
         me = this;
         _playerPaperDoll = profileItems as ILocalPaperDoll;
         ItemNames.loadoutListener = this.onLoadoutNames;
      }
      
      override public function get height() : Number
      {
         return 902;
      }
      
      override public function get width() : Number
      {
         return 580;
      }
      
      public function set _relocateFunction(value:Function) : void
      {
         trace("LocalPlayerProfile::set",value);
         _relocateFunctionRef = value;
      }
      
      // Every move of the kit (the paper doll's, the inventory's, the dialogs') goes through it.
      public function get _relocateFunction() : Function
      {
         trace("LocalPlayerProfile::get",this._relocateFunctionRef);
         return this._relocateFunctionRef == null ? null : this.predictMove;
      }

      // The exe's relocate_item, then the guess and its mark when the moves are ones the panel
      // shows at once. An exe that sends nothing (no move while a match is found) still has the
      // mark answered, and the guess goes. The exe sets the relocate function once it takes the
      // movie's calls, so a mark is not lost the way an ask made while the movie loads is. Moves
      // of an item bought by guess are held: sent at the buy's answer, with the server's id.
      private function predictMove(moves:Array) : *
      {
         if(RangeSandbox.refuses("relocate_item",moves))
         {
            return false;
         }
         var made:Object = this.movesGuess(moves);
         var step:int = made == null ? Guesses.ASK : this._guesses.guess(made);
         if(step == Guesses.DROP)
         {
            return false;
         }
         if(step == Guesses.HOLD)
         {
            this.drawParts(Guesses.parts(made),false);
            return true;
         }
         var send:Function = this._relocateFunctionRef;
         var result:* = send(moves);
         if(made != null)
         {
            this.asked(made);
         }
         return result;
      }

      // The guess of a relocate list: MOVES when every move is of a shown kit's item that is no
      // stack (a stack's count is the server's: it buys rounds and fits them to the slot), SEND
      // when it names an item bought by guess otherwise, null when it is no guess.
      private function movesGuess(moves:Array) : Object
      {
         if(moves == null || moves.length == 0)
         {
            return null;
         }
         var kit:Object = this._guesses.shown(Guesses.KIT);
         var shown:Boolean = kit != null;
         var held:Boolean = false;
         for each(var move:Object in moves)
         {
            var item:ItemData = this._playerInventory.getInventoryItem(uint(move.id));
            held = held || Guesses.guessedId(uint(move.id));
            if(item == null || item.isStack || !shown || Relocation.placed(kit,move) == null)
            {
               shown = false;
            }
         }
         if(shown)
         {
            return {kind:Guesses.MOVES,moves:moves};
         }
         return held ? {kind:Guesses.SEND,moves:moves} : null;
      }

      // A guessed request went out: its mark after it, its panel unlocked, the guess shown.
      private function asked(made:Object) : void
      {
         this.marked(made);
         this.drawParts(Guesses.parts(made),false);
      }

      // A guessed request went out: its mark after it, its panel unlocked.
      private function marked(made:Object) : void
      {
         this.askServer(ACTION_MARK);
         if(this.unlockElement != null)
         {
            if(made.kind == Guesses.SELL)
            {
               this.unlockElement(LobbyMenu.INVENTORY_ELEMNENT_ID);
            }
            else if(made.kind == Guesses.BUY)
            {
               this.unlockElement(LobbyMenu.SHOP_ELEMNENT_ID);
            }
            if(made.kind == Guesses.MOVES || made.kind == Guesses.SEND || made.kind == Guesses.BUY && made.slot != ItemPlace.INVENTORY)
            {
               this.unlockElement(LobbyMenu.PAPERDOLL_ELEMNENT_ID);
            }
         }
      }

      // A guess held for its ids, sent now with the server's (Guesses.answer).
      private function sendHeld(made:Object) : void
      {
         if(made.kind == Guesses.CALL)
         {
            sendCall(made);
            return;
         }
         if(made.kind == Guesses.SELL)
         {
            exe("sell_ok_clicked",made.id,made.steps);
         }
         else if(made.kind != Guesses.REROLL)
         {
            var send:Function = this._relocateFunctionRef;
            send(made.moves);
         }
         this.asked(made);
      }

      // MessageAsk's OK, after it sent the buy (buy_ok_clicked; into a slot relocate_item with
      // item id 0 from the shop): shown at once. Not a bundle, nor a stack dropped on a slot (the
      // ammo window's request, not guessed). `data`: the dialog's (uid, count in steps, price a
      // step, seller, clip_size, is_stack, targetSlot, sourceSlot). The guessed ids of the items it
      // made (one for a stack), null when it guessed none.
      public static function bought(data:Object) : Array
      {
         var slot:uint = uint(data.targetSlot);
         var steps:uint = uint(data.count);
         if(me == null || steps == 0 || data.price == undefined || data.sell != undefined || uint(data.sourceSlot) == ItemPlace.BUNDLE || slot != ItemPlace.INVENTORY && data.is_stack)
         {
            return null;
         }
         var ids:Array = [];
         for(var i:uint = 0; i < (data.is_stack ? 1 : steps); i++)
         {
            ids.push(Guesses.newId());
         }
         var made:Object = {
            kind:Guesses.BUY,
            dictId:uint(data.uid),
            steps:steps,
            units:(data.is_stack ? steps * Math.max(1,uint(data.clip_size)) : 0),
            cost:uint(Math.ceil(steps * Number(data.price))),
            seller:int(data.seller),
            slot:slot,
            kit:me.profileId,
            ids:ids
         };
         me._guesses.guess(made);
         me.asked(made);
         return ids;
      }

      // A sale (MessageAskSell, the inventory's Sell all): `steps` of the item (clips of a stack),
      // `price` a step's pay. Shown at once; an item bought by guess is sold at its buy's answer.
      public static function sell(id:uint, steps:uint, price:Number, isStack:Boolean, clip:uint) : void
      {
         sellAll([sale(id,steps,price,isStack,clip)]);
      }

      // A sale as `sell` takes it.
      public static function sale(id:uint, steps:uint, price:Number, isStack:Boolean, clip:uint) : Object
      {
         return {
            kind:Guesses.SELL,
            id:id,
            steps:steps,
            units:(isStack ? steps * Math.max(1,clip) : 0),
            pay:uint(Math.ceil(steps * price))
         };
      }

      // Sales made at once (`sale`s; Sell duplicates): each sent as `sell` sends one, drawn once
      // after the last. One draw per sale rebuilt the whole inventory list each time.
      public static function sellAll(sales:Array) : void
      {
         if(RangeSandbox.refuses("sell_ok_clicked",sales))
         {
            return;
         }
         var drawn:int = 0;
         for each(var made:Object in sales)
         {
            var step:int = me._guesses.guess(made);
            if(step == Guesses.ASK)
            {
               exe("sell_ok_clicked",made.id,made.steps);
               me.marked(made);
            }
            if(step != Guesses.DROP)
            {
               drawn |= Guesses.parts(made);
            }
         }
         if(drawn != 0)
         {
            me.drawParts(drawn,false);
         }
      }

      // The server's last inventory entry of `id` (null: none), whatever is shown.
      public function serverItem(id:uint) : Object
      {
         for each(var entry:Object in this._guesses.latest(Guesses.INVENTORY))
         {
            if(uint(entry.id) == id)
            {
               return entry;
            }
         }
         return null;
      }

      // The parts drawn again: the inventory first (the kit's items are its items), the kit, the
      // silver. `fromServer`: the server's own state is new in them.
      private function drawParts(parts:int, fromServer:Boolean) : void
      {
         if(this.showSync != null)
         {
            this.showSync(this._guesses.made > 0);
         }
         if((parts & Guesses.INVENTORY) != 0)
         {
            var items:Array = this._guesses.shown(Guesses.INVENTORY);
            if(items != null)
            {
               if(!Guesses.same(items,this._inventoryShown))
               {
                  this._inventoryShown = items;
                  this._playerInventory.setupInventoryData(items.concat());
               }
               // the root's windows take every inventory that comes, the same one too: an open
               // upgrade window puts back what it showed before a refused attach (itemUpdated)
               if(this.inventoryDrawn != null)
               {
                  this.inventoryDrawn();
               }
            }
         }
         if((parts & Guesses.KIT) != 0)
         {
            this.showKit(fromServer);
         }
         if((parts & Guesses.MONEY) != 0 && this.showMoney != null)
         {
            var silver:* = this._guesses.shown(Guesses.MONEY);
            if(silver != null)
            {
               this.showMoney(uint(silver));
            }
         }
      }
      
      // Asks the game for `moves` (each made by Relocation.move). The way to ask: Scaleform throws
      // "is not a function" when the getter _relocateFunction is called in place on a variable of
      // this class, and a drop handler that throws leaves its drag on the cursor.
      public function relocate(moves:Array) : void
      {
         this.predictMove(moves);
      }

      public function get paperDoll() : ILocalPaperDoll
      {
         return this._playerPaperDoll;
      }
      
      public function get btnSetAmmo() : Button
      {
         return this.ammoContainer.btn_apply;
      }
      
      public function setAmmoShare(value:IAmmoShare) : void
      {
         _ammo_share = value;
         this._ammo_share.registerWeightTextField(this.playerWeight.textFieldValue);
      }
      
      public function getRelativeData(value:Object) : Object
      {
         if(value.superCategory == SuperCategory.AMMO)
         {
            return null;
         }
         var equippedItems:DataProvider = profileItems.dataProvider as DataProvider;
         if(equippedItems)
         {
            var l:uint = equippedItems.length;
            for(var j:uint = 0; j < l; j++)
            {
               var itemData:ItemData = equippedItems[j];
               // a booster and a medicine share a category and nothing else: not compared
               if((itemData.quickSlotItemSize == QuickSlotSize.WHOLE) != (value.quickSlotItemSize == QuickSlotSize.WHOLE))
               {
                  continue;
               }
               if(itemData.category == value.category || itemData.isWeapon && value.isWeapon && itemData.oneHanded == value.oneHanded)
               {
                  if(itemData.itemId == value.itemId)
                  {
                     return null;
                  }
                  return itemData;
               }
            }
         }
         return null;
      }
      
      override public function set enabled(value:Boolean) : void
      {
         profileItems.enabled = value;
         this.btnShowAmmo.enabled = value;
         this.lockPresets(!value);
         if(this.btnShowAmmo.selected && value == false)
         {
            this.onAmmoButton();
         }
      }
      
      override public function set x(value:Number) : void
      {
         super.x = int(value * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(value:Number) : void
      {
         super.y = int(value * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      public function get_ammo_share() : IAmmoShare
      {
         return this._ammo_share;
      }
      
      override public function registerInventory(link:IItemFactory) : void
      {
         _playerInventory = link as IInventoryItemFactory;
         _inventory = link;
         this._playerPaperDoll.registerInventory(this._playerInventory);
      }
      
      public function registerRelocateFunction(link:Function) : void
      {
         trace("PP:registerRelocateFunction");
         _relocateFunction = link;
      }
      
      public function updateWeight(cur:Number, max:Number, effects:WeightEffects = null) : void
      {
         _weightC = cur;
         _weightM = max;
         _weightEffects = effects;
         // The row's boxes start as far from the panel's left side as the weight's ends from its right.
         if(_weightIndicator == null) _weightIndicator = new WeightIndicator(playerWeight,width - KitStatIndicator.boxOf(playerWeight).right);
         showWeight();
         this._playerPaperDoll.ammoControl.update(null,"player_profile");
      }
      
      // The selected kit's own player modifiers (the skills), from the exe; null until it sends them.
      private var _kitModifiers:KitModifiers;

      public function setKitModifiers(kit:KitModifiers) : void
      {
         _kitModifiers = kit;
      }

      // A technical skill's rank in the selected kit (0 before the exe sends the kit's modifiers).
      public static function technicalRank(skill:int) : int
      {
         return me == null || me._kitModifiers == null ? 0 : me._kitModifiers.technicalRank(skill);
      }

      // What a match adds to a weapon's stats in the selected kit: its skills and its armour.
      public function matchEffects() : MatchEffects
      {
         var items:DataProvider = profileItems.dataProvider as DataProvider;
         var kit:Array = [];
         for(var i:uint = 0; items != null && i < items.length; i++) kit.push(items[i]);
         return new MatchEffects(_kitModifiers,kit);
      }

      // The selected kit's effects while Alt is held over a weapon's, a medicine's, a grenade's or a trap's card; null otherwise (the
      // card shows the item's own stats).
      public static function heldMatchEffects(item:Object) : MatchEffects
      {
         return MainScene.isAlt && me != null && MatchEffects.covers(item) ? me.matchEffects() : null;
      }

      public function enableSecondWeapon(value:Boolean) : void
      {
         this._playerPaperDoll.enableSecondWeapon(value);
      }
      
      public function allowSecondaryTwoHandedWeapon(value:Boolean) : void
      {
         this._playerPaperDoll.allowSecondaryTwoHandedWeapon(value);
      }
      
      public function lock(state:Boolean, arg:uint) : void
      {
         if(state)
         {
            this._playerPaperDoll.lockSlot(state,arg);
            profileItems.enabled = false;
         }
         else
         {
            this._playerPaperDoll.lockSlot(state,0);
            profileItems.enabled = true;
         }
         this._ammo_share.enabled = !state;
         this.btnShowAmmo.enabled = !state;
         this.lockPresets(state);
      }
      
      public function onDrag(e:DragEvent) : void
      {
         if(e == null || e.dragData == null)
         {
            return;
         }
         if(e.type == "dragStart")
         {
            this._playerPaperDoll.selectAgeements(e.dragData.category,e.dragData.dictId,e.dragData.oneHanded,false,e.dragData.itemId);
         }
         else
         {
            this._playerPaperDoll.deselectAgeements();
         }
      }
      
      public function fillEquippedItems() : void
      {
         var equippedItems:DataProvider = profileItems.dataProvider as DataProvider;
         var changed:Boolean = false;
         trace("fillEquippedItems",equippedItems);
         if(equippedItems)
         {
            var l:uint = equippedItems.length;
            for(var j:uint = 0; j < l; j++)
            {
               var itemData:ItemData = equippedItems[j];
               var item:ItemData = this._playerInventory.getInventoryItem(itemData.itemId);
               if(!item)
               {
                  trace("failedToCreateItem");
               }
               else
               {
                  trace("fillItem");
                  var new_value:int = item.isStack ? (itemData.value) : (item.value);
                  // The inventory's item changed (its entry: another stamp; a modifier written to
                  // it): the kit's copy is made again, and its cell alone drawn again.
                  if(itemData.stamp != item.stamp || itemData.value != new_value || itemData.modifiers != item.modifiers || itemData.rank != item.rank)
                  {
                     var fresh:ItemData = item.clone();
                     fresh.value = new_value;
                     fresh.count = itemData.count;
                     fresh.enabled = itemData.enabled;
                     fresh.slotId = itemData.slotId;
                     fresh.descriptor = itemData.descriptor;
                     equippedItems[j] = fresh;
                     this._slotItems[itemData.descriptor] = fresh;
                     changed = true;
                     this._playerPaperDoll.onItemUpdated(fresh.slotId);
                  }
                  if(item && !item.isStack)
                  {
                     item.equipped = true;
                  }
               }
            }
            if(changed)
            {
               trace("invalidateOnEquipped");
               equippedItems.invalidate();
            }
         }
         // A bonus rerolled changes the speed and the regeneration without a weight callback.
         if(_weightIndicator != null) showWeight();
      }
      
      // The weight row with the kit as it is: the weight, the speed and the regeneration, each
      // with what the kit's items add, and the bonus of the whole armour set the kit wears, if any.
      // The regeneration needs the kit's own modifiers (the skills).
      private function showWeight() : void
      {
         var kit:KitItems = kitItems();
         _weightIndicator.update(_weightC,_weightM,_weightEffects == null ? null : _weightEffects.withItems(kit),
            _kitModifiers == null ? null : RegenerationExplanation.of(_kitModifiers,kit));
         // Left of the helmet, from the cells' left side (the backpack's): the room the cells leave in the helmet's row.
         if(_setBonus == null) _setBonus = new KitSetBonus(this,profileItems.slotHead,profileItems.slotBack.getBounds(this).left);
         _setBonus.showWorn(this.wornDicts());
      }
      
      // The dictionary ids of what the kit wears, slot by slot as the kit lists them.
      private function wornDicts() : Array
      {
         var items:DataProvider = profileItems.dataProvider as DataProvider;
         var dicts:Array = [];
         for(var i:uint = 0; items != null && i < items.length; i++)
         {
            if(items[i] != null) dicts.push(uint(items[i].dictId));
         }
         return dicts;
      }
      
      // What each of the kit's items adds (KitItems): the armour's and the pockets'
      // movement (prop 105), carry limit (prop 106), energy costs (props 116 and 189), health and
      // stamina regeneration (props 103, 104) and health regeneration's delay and limit (props 171,
      // 172) from their modifications (built-in, rolled,
      // defects), one entry an item by its displayed name, and the first weapon's own
      // movement parameter (the weapon in hand).
      // A whole set's place among a total's sources: after every slot's item.
      private static const SET_SOURCE:int = 1000;

      private function kitItems() : KitItems
      {
         var items:DataProvider = profileItems.dataProvider as DataProvider;
         var kit:KitItems = new KitItems();
         for(var i:uint = 0; items != null && i < items.length; i++)
         {
            var item:ItemData = items[i] as ItemData;
            if(item == null) continue;
            var armour:Boolean = item.slotId >= ProfileSlot.HEAD && item.slotId <= ProfileSlot.FOOT;
            var pocket:Boolean = item.slotId >= ProfileSlot.QUICK_1 && item.slotId <= ProfileSlot.QUICK_6;
            if(armour || pocket)
            {
               // A pocket's booster has the effect's own icon (the shop's consumables
               // filter icon is a thin stroke that suits none of them); armour its group's.
               var group:Object = armour ? item.category : null;
               if(propOf(item,105) != 0) kit.speed.push({name:item.name,value:propOf(item,105),category:group,slot:item.slotId});
               if(propOf(item,106) != 0) kit.limit.push({name:item.name,value:propOf(item,106),category:group,slot:item.slotId});
               if(propOf(item,116) != 0) kit.stamina.push({name:item.name,value:propOf(item,116),category:group,slot:item.slotId});
               var energyFactor:Number = propOf(item,189);
               if(energyFactor != 0) kit.stamina.push({name:item.name,value:energyFactor,category:group,slot:item.slotId,index:67});
               if(propOf(item,103) != 0) kit.regeneration.push({name:item.name,value:propOf(item,103),category:group,slot:item.slotId});
               if(propOf(item,104) != 0) kit.staminaRegeneration.push({name:item.name,value:propOf(item,104),category:group,slot:item.slotId});
               if(propOf(item,171) != 0) kit.regenerationDelay.push({name:item.name,value:propOf(item,171),category:group,slot:item.slotId});
               if(propOf(item,172) != 0) kit.regenerationLimit.push({name:item.name,value:propOf(item,172),category:group,slot:item.slotId});
            }
            else if(item.slotId == ProfileSlot.WEAPON_1 && propOf(item,105) != 0)
               kit.weapon = {name:item.name,value:propOf(item,105),category:item.category,killIcon:killIconOf(item)};
         }
         // A whole armour set's bonus: a source of its own in each total it changes, after the
         // items, "Set bonus". The kit's own floats hold it (the server's sum), so each
         // total takes it out of its float's row (KitItems.fromBlock).
         var set:ArmourSet = ArmourSet.whole(this.wornDicts());
         for each(var line:Object in set != null ? set.lines : [])
         {
            var list:Array = kit.listOf(line.index);
            if(list == null) continue;
            var source:Object = {name:LocalizationData.getName("st_srp_armour_set_bonus"),value:line.add,category:null,slot:SET_SOURCE,inBlock:true};
            if(line.index == 67) source.index = 67;
            list.push(source);
         }
         // Armour head to boots, then the pockets: the tooltips list them so.
         kit.speed.sortOn("slot",Array.NUMERIC);
         kit.limit.sortOn("slot",Array.NUMERIC);
         kit.stamina.sortOn("slot",Array.NUMERIC);
         kit.regeneration.sortOn("slot",Array.NUMERIC);
         kit.staminaRegeneration.sortOn("slot",Array.NUMERIC);
         kit.regenerationDelay.sortOn("slot",Array.NUMERIC);
         kit.regenerationLimit.sortOn("slot",Array.NUMERIC);
         return kit;
      }
      
      // The sum of a property over the item's modifications (built-in, rolled, defects):
      // 105 movement speed, 106 carry limit (kg), 103 health and 104 stamina regeneration, 171
      // regeneration delay (s), 172 regeneration limit.
      // A weapon's kill feed icon (ui_desc/combat_log_icon, property 161: weapon-kill-icon-ui-1), or -1.
      private static function killIconOf(item:ItemData) : int
      {
         for each(var prop:Object in item.properties)
            if(prop.prop_id == 161 && isFinite(ModificationRolls.value(prop))) return int(ModificationRolls.value(prop));
         return -1;
      }
      
      private static function propOf(item:ItemData, propId:uint) : Number
      {
         var sum:Number = 0;
         for each(var modifier:Object in item.modifiers)
            for each(var prop:Object in modifier.props)
               if(prop.prop_id == propId && isFinite(ModificationRolls.value(prop))) sum += ModificationRolls.value(prop);
         return sum;
      }
      
      public function refillItem(value:uint) : void
      {
         trace("pp:refillItem");
         var currentItems:DataProvider = profileItems.dataProvider as DataProvider;
         var l:uint = currentItems.length;
         for(var i:uint = 0; i < l; i++)
         {
            var item:ItemData = currentItems[i];
            if(item && item.itemId == value)
            {
               var currentItemDescr:ItemData = this._playerInventory.getInventoryItem(value);
               var newItem:ItemData = currentItemDescr.clone();
               newItem.value = newItem.isStack ? item.value : currentItemDescr.value;
               newItem.slotId = item.slotId;
               newItem.descriptor = item.descriptor;
               newItem.enabled = item.enabled;
               currentItems[i] = newItem;
               this._slotItems[item.descriptor] = newItem;
               currentItems.invalidate();
               this._playerPaperDoll.onItemUpdated(item.slotId);
               currentItemDescr.equipped = true;
               return;
            }
         }
      }
      
      public function setPlayerSpeed(value:uint) : void
      {
      }
      
      public function handleUnresolvedItems() : void
      {
         var l:uint = this._unresolvedItems.length;
         if(!l)
         {
            return;
         }
         for(var i:uint = 0; i < l; i++)
         {
            var profileItemData:Object = this._unresolvedItems[i];
            var currentItemDescr:ItemData = this._playerInventory.getInventoryItem(profileItemData.itemId);
            if(currentItemDescr)
            {
               var item:ItemData = this.createItem(profileItemData,currentItemDescr);
               this._convertedItems.push(item);
               profileItems.dataProvider = new DataProvider(this._convertedItems);
            }
         }
         for(var j:uint = 0; j < this._convertedItems.length; j++)
         {
            item = this._playerInventory.getInventoryItem(this._convertedItems[j].itemId);
            if(item && !item.isStack)
            {
               item.equipped = true;
            }
         }
      }
      
      override protected function handleUnresolvedItem(value:Object) : void
      {
         this._unresolvedItems.push(value);
      }
      
      override protected function getItemData(value:Object) : ItemData
      {
         return this._playerInventory.getInventoryItem(value.itemId);
      }
      
      // The exe's account of the kit shown: drawn now, or held while a perk switch of that kit is
      // asked (PerkSwitch), to be drawn with its answer.
      override public function fillProfileItems(data:Object) : void
      {
         this.perkStep(PerkSwitch.FILL,data);
      }

      // The server's inventory (setup_inventory_data), the same.
      public function fillInventory(items:Array) : void
      {
         this.drawParts(this._guesses.server(Guesses.INVENTORY,items),true);
      }

      // The server's silver (set_account_money, the account's), the same.
      public function fillMoney(silver:uint) : void
      {
         this.drawParts(this._guesses.server(Guesses.MONEY,silver),true);
      }

      // One item of the server's inventory again (update_inventory_item; the exe sends it for a
      // modification chosen, lobby-prediction.md): the server's state updated and the guesses laid
      // over it, as for a whole inventory. The entry the root is to draw alone when what is shown
      // differs from what was drawn in that item only (with a guess on it, the guess on top) and the
      // list has it; else the whole inventory is drawn here and null returned.
      public function fillInventoryItem(value:Object) : Object
      {
         this._guesses.serverItem(value);
         var items:Array = this._guesses.shown(Guesses.INVENTORY);
         var alone:Object = items == null ? null : onlyChanged(items,this._inventoryShown,uint(value.id));
         if(alone != null && this._playerInventory.getInventoryItem(uint(value.id)) != null)
         {
            this._inventoryShown = items;
            return alone;
         }
         this.drawParts(Guesses.INVENTORY,true);
         return null;
      }

      // The entry of item `id` in `items` when `items` are `drawn` but for it (the same entries,
      // in order, all others the same), else null.
      private static function onlyChanged(items:Array, drawn:Array, id:uint) : Object
      {
         if(drawn == null || items.length != drawn.length)
         {
            return null;
         }
         var found:Object = null;
         for(var i:int = 0; i < items.length; i++)
         {
            if(uint(items[i].id) == id && uint(drawn[i].id) == id)
            {
               found = items[i];
            }
            else if(items[i] !== drawn[i] && !Guesses.same(items[i],drawn[i]))
            {
               return null;
            }
         }
         return found;
      }

      // The kit shown: drawn only when it differs from the kit drawn (a guess made or forgotten, a
      // kit of the server's that no guess showed). The server's kit as a guess showed it draws
      // nothing.
      private function showKit(fromServer:Boolean) : void
      {
         var data:Object = this._guesses.shown(Guesses.KIT);
         if(data == null)
         {
            return;
         }
         var content:String = this.kitContent(data);
         if(content != this._kitDrawn)
         {
            this._kitDrawn = content;
            this.drawKit(data);
         }
         // The presets' levels follow the inventory: asked again, for the server's.
         if(fromServer)
         {
            this.askPresets();
         }
      }

      // Everything a kit's drawing depends on, the same text for the same kit whatever its items'
      // order: its own fields, the pockets' rules (a pocket's units are drawn from them), and each
      // item's slot, with a stack's count and a lock. An item that is no stack has no count of its
      // own (a guess's entry and the server's differ in it).
      private function kitContent(kit:Object) : String
      {
         var fields:Array = [];
         for(var key:String in kit)
         {
            if(key != "items")
            {
               fields.push(key + "=" + kit[key]);
            }
         }
         fields.sort();
         var worn:Array = [];
         for each(var entry:Object in kit.items)
         {
            var item:ItemData = this._playerInventory.getInventoryItem(uint(entry.itemId));
            // an item the inventory lacks is not drawn, until the inventory has it: another kit then
            worn.push(uint(entry.itemId) + "@" + uint(entry.slotId) + (item == null ? "?" : (item.isStack ? "x" + uint(entry.condition_or_stack) : ""))
               + (entry.enabled != undefined && !entry.enabled ? "!" : ""));
         }
         worn.sort();
         return fields.join(",") + ":" + PlayerInfo.pockets().key + ":" + worn.join(",");
      }

      // The presets' uses as shown: the server's last, with the kit shown as it is shown now, a
      // guess on it too (the panels show the server's state with the waiting clicks made on it,
      // and the loadout marks are part of it). The rule is the server's (session's
      // presets::uses): the active preset uses what a kit of the account holds. So the shown
      // kit's bit of an item is whether that kit, as shown, holds it, and the active preset's bit
      // whether any kit does; the other kits and the other presets are the server's. The item
      // ids whose presets differ from those shown before (their tiles' marks).
      private function showUses() : Array
      {
         var id:String;
         var at:int = this.perkKit();
         var kit:Object = this._guesses.shown(Guesses.KIT);
         // The server says the kits when any item has one. A list without them (a server
         // before them), or before the kits' K row or the kit itself: shown as the server said.
         var kits:Boolean = false;
         for(id in this._usesServer)
         {
            kits = kits || int(this._usesServer[id]) >> USES_KITS != 0;
         }
         var known:Boolean = kits && at >= 0 && kit != null && uint(kit.profileId) == uint(_profileId);
         var held:Object = {};
         var codes:Object = {};
         for(id in this._usesServer)
         {
            codes[id] = int(this._usesServer[id]);
         }
         if(known)
         {
            for each(var entry:Object in kit.items)
            {
               held[String(uint(entry.itemId))] = true;
               if(codes[String(uint(entry.itemId))] == undefined)
               {
                  codes[String(uint(entry.itemId))] = 0;
               }
            }
         }
         var kitBit:int = 1 << USES_KITS + at;
         var active:int = 1 << this._presetAt;
         var uses:Object = {};
         var changed:Array = [];
         for(id in codes)
         {
            var code:int = codes[id];
            if(known)
            {
               code = held[id] ? code | kitBit : code & ~kitBit;
               code = code >> USES_KITS != 0 ? code | active : code & ~active;
            }
            if((code & USES_PRESETS) != 0)
            {
               uses[id] = code & USES_PRESETS;
            }
            if(int(uses[id]) != int(this._presetUses[id]))
            {
               changed.push(uint(id));
            }
         }
         for(id in this._presetUses)
         {
            if(codes[id] == undefined)
            {
               changed.push(uint(id));
            }
         }
         this._presetUses = uses;
         return changed;
      }

      // The kit drawn: the paper doll given its items, and the inventory's tiles of the items put
      // on or taken off drawn again (their worn mark, their loadout mark), no other tile.
      private function drawKit(data:Object) : void
      {
         this.tellCharacter(data);
         trace("fillProfileItems",data.items.length,"guesses",this._guesses.made);
         var item:ItemData;
         var wornBefore:Object = {};
         var oldData:DataProvider = profileItems.dataProvider as DataProvider;
         if(oldData)
         {
            for(var j:uint = 0; j < oldData.length; j++)
            {
               item = this._playerInventory.getInventoryItem(oldData[j].itemId);
               if(item && !item.isStack)
               {
                  wornBefore[item.itemId] = true;
                  item.equipped = false;
               }
            }
         }
         this._unresolvedItems.length = 0;
         this.tellQuickKeys(uint(data.profileId));
         this._slotItemsBefore = this._slotItems;
         this._slotItems = {};
         super.fillProfileItems(data);
         // The cells drawn now, in the call that told the exe's character: a new data provider is
         // drawn at the movie's next frame, a frame or two after the character changed.
         (profileItems as UIComponent).validateNow();
         this._slotItemsBefore = {};
         var changed:Array = [];
         var newData:DataProvider = profileItems.dataProvider as DataProvider;
         for(var i:uint = 0; newData != null && i < newData.length; i++)
         {
            item = this._playerInventory.getInventoryItem(newData[i].itemId);
            if(item && !item.isStack)
            {
               if(wornBefore[item.itemId])
               {
                  delete wornBefore[item.itemId];
               }
               else
               {
                  changed.push(item.itemId);
               }
            }
         }
         for(var id:String in wornBefore)
         {
            changed.push(uint(id));
         }
         // the loadout marks follow the kit shown: a stack's tile too, which has no worn mark
         for each(var marked:uint in this.showUses())
         {
            if(changed.indexOf(marked) == -1)
            {
               changed.push(marked);
            }
         }
         trace("PP:invalidateItems");
         this._playerInventory.redrawItems(changed,true);
      }
      
      // The kit shown, for the exe's lobby character (patch 300, lobby-dress.md): the kit's id,
      // then a slot and its item's id for every item worn. The character draws this kit and no
      // other: the server's with every guess laid over it, as the paper doll shows it. An item
      // bought by guess has no id for the exe yet (a guessed id never leaves the movie): 0, and
      // the character waits for its answer.
      private function tellCharacter(kit:Object) : void
      {
         var call:Array = ["srp_shown_kit",uint(kit.profileId)];
         for each(var item:Object in kit.items)
         {
            call.push(uint(item.slotId),Guesses.guessedId(uint(item.itemId)) ? 0 : uint(item.itemId));
         }
         exe.apply(null,call);
      }

      // A slot's item for the paper doll: the one given it before while it shows the same, else a
      // new copy of the inventory's.
      override protected function createItem(profileItem:Object, inventoryData:ItemData) : ItemData
      {
         if(!inventoryData.isStack)
         {
            inventoryData.equipped = true;
         }
         var slot:uint = uint(profileItem.slotId);
         var enabled:Boolean = profileItem.enabled != undefined ? profileItem.enabled : true;
         var value:uint = inventoryData.isStack ? profileItem.condition_or_stack : inventoryData.value;
         var itemData:ItemData = this._slotItemsBefore[slot];
         if(itemData != null && itemData.itemId == inventoryData.itemId && itemData.stamp == inventoryData.stamp && itemData.value == value && itemData.enabled == enabled)
         {
            // the paper doll moves an ammo item to its weapon's slot (sortAmmo): the kit's again
            itemData.slotId = slot;
         }
         else
         {
            itemData = super.createItem(profileItem,inventoryData);
            itemData.descriptor = itemData.slotId;
         }
         this._slotItems[slot] = itemData;
         return itemData;
      }
      
      public function swapQuickSlots(value_1:int, value_2:int) : void
      {
         this._ammo_share.swapElements(value_1,value_2);
      }
      
      protected function onLocal(value:String = "") : void
      {
         this.playerWeight.textFieldLabel.text = LocalizationData.getName("equipment_weight");
         if(_weightIndicator != null) _weightIndicator.refresh();
         if(_setBonus != null) _setBonus.showWorn(this.wornDicts());
         this.btnShowAmmo.label = LocalizationData.getName("show_ammo");
         this.showPresetTitle();
      }
      
      override protected function init(e:Event) : void
      {
         super.init(e);
         this.btnShowAmmo.toggle = true;
         trace("PlayerProfileInit");
         LocalizationData.addCallback(this.onLocal,"equipment_weight");
         LocalizationData.addButton(this.ammoContainer.btn_cancel,"cancel");
         LocalizationData.addButton(this.ammoContainer.btn_apply,"refill_ammo_btn");
         // The two boxes are gone (see their declaration).
         this.checkbox_autorepair.visible = this.checkbox_autobuy.visible = false;
         trace("PlayerProfileInit2",this._ammo_share,this.ammoContainer,this.btnShowAmmo);
         // the rows over the buttons and under the mask, where they were (the cost row is gone: AmmoContainer)
         this.ammoContainer.addChildAt(this._ammo_share as DisplayObject,this.ammoContainer.getChildIndex(this.ammoContainer.maskSprite));
         this._ammo_share.x = 10;
         this._ammo_share.y = 10;
         this._ammo_share.acceptButton = this.ammoContainer.btn_apply;
         this._ammo_share.cancelButton = this.ammoContainer.btn_cancel;
         this.btnShowAmmo.addEventListener(ButtonEvent.CLICK,this.onAmmoButton);
         this.ammoContainer.shift = -575;
         this.ammoContainer.addEventListener(Event.CLOSE,this.onAmmoButtonSwitch);
         this.makePresets();
      }
      
      private function onAmmoButtonSwitch(e:Event) : void
      {
         if(this.btnShowAmmo.selected == true)
         {
            this.btnShowAmmo.selected = false;
            this.onAmmoButton();
         }
      }
      
      private function onAmmoButton(e:Event = null) : void
      {
         trace("onAmmoButton",this.btnShowAmmo.selected,this.ammoContainer);
         if(this.btnShowAmmo.selected)
         {
            ExternalInterface.call("sound_play",UiSound.MENU_SLIDE_OUT);
            this._ammo_share.shown = true;
            this.btnShowAmmo.label = LocalizationData.getName("hide_ammo");
            if(this._tween)
            {
               this._tween.reset();
               this._tween.paused = true;
            }
            stage.focus = this.ammoContainer;
            trace("ammo_container_showed");
            ExternalInterface.call("ammo_container_showed");
            _tween = new Tween(250,this.ammoContainer,{shift:0},{ease:Strong.easeOut});
         }
         else
         {
            ExternalInterface.call("sound_play",UiSound.MENU_SLIDE_IN);
            this.btnShowAmmo.label = LocalizationData.getName("show_ammo");
            if(this._tween)
            {
               this._tween.reset();
               this._tween.paused = true;
            }
            stage.focus = this;
            if(this.ammoContainer.btn_apply.enabled)
            {
               this._ammo_share.setAmmo();
            }
            this._ammo_share.shown = false;
            _tween = new Tween(250,this.ammoContainer,{shift:-575},{ease:Strong.easeOut});
         }
      }
      
      private function changeIndexByFilter(e:IndexEvent) : void
      {
         if(e.index == 0)
         {
            this._playerPaperDoll.ammoControl.reflow(null,"playerProfile",AmmoView.ALL);
         }
         else
         {
            this._playerPaperDoll.ammoControl.reflow(null,"playerProfile",-1);
         }
      }
      
      // PlayerRanking.fillPlayers: the row at ACTION_MARK is the answer to a mark (true: taken).
      public static function answerTake(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null || Number(rows[0].place) != ACTION_MARK)
         {
            return false;
         }
         var head:Array = String(rows[0].nickname).split(";");
         if(me != null && head[0] == "K1")
         {
            me.takeAnswer(int(head[1]));
         }
         return true;
      }

      // `K1;1`: the oldest guess is answered; `K1;0` (any other too): none will be. The guesses
      // held for the items a buy made go out now, with the server's ids.
      private function takeAnswer(answer:int) : void
      {
         if(answer == 0)
         {
            RerollPreview.clear();
            this.askServer(RerollPreview.START);
            if(this.resetRerollWindow != null)
            {
               this.resetRerollWindow();
            }
         }
         var answered:Object = this._guesses.answer(answer);
         if(answered.rollItem) RerollPreview.confirmed(answered.rollItem);
         for each(var dropped:Object in answered.dropped)
         {
            if(dropped.kind == Guesses.REROLL) RerollPreview.confirmed(dropped.rollItem);
            else if(dropped.kind == Guesses.CALL) dropCall(dropped);
         }
         this.drawParts(answered.adopted,true);
         this.drawParts(answered.redraw & ~answered.adopted,false);
         for each(var made:Object in answered.released)
         {
            this.sendHeld(made);
         }
      }

      // PlayerRanking.fillPlayers, first: rows of the presets' range are
      // the list (true: taken).
      public static function presetsTake(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null)
         {
            return false;
         }
         var place:Number = Number(rows[0].place);
         if(place < PRESETS_FIRST || place > PRESETS_LAST)
         {
            return false;
         }
         if(me != null)
         {
            try
            {
               me.takePresets(rows);
            }
            catch(e:Error)
            {
            }
         }
         return true;
      }
      
      // The reasons (presets.md's table): bits of the list's `<blocks>`,
      // each with its text (the maintenance's: %1$s its minutes).
      private static const BLOCK_MAINTENANCE:int = 32;
      
      private static const REASONS:Array = [
         {"bit":1,"key":"st_srp_loadout_block_locked"},
         {"bit":2,"key":"st_srp_loadout_block_shared_slot"},
         {"bit":4,"key":"st_srp_loadout_block_pocket_twice"},
         {"bit":8,"key":"st_srp_loadout_block_ammo"},
         {"bit":16,"key":"st_srp_loadout_block_weapon"},
         {"bit":BLOCK_MAINTENANCE,"key":"st_srp_loadout_block_maintenance"}
      ];
      
      // A squad member that is not its leader (the owner's of 2026-10-31,
      // squads.md): its Play greyed all the time, and it goes into no room on
      // its own (Join, Queue, a friend's room, a PIN, a new room); its
      // leader's take it. The server refuses them too (code 17).
      public static function squadSoldier() : Boolean
      {
         return PlayerInfo.isInSquad && !PlayerInfo.commander;
      }
      
      // StatusPanel.showRoomsPlay: Play greyed while any reason holds, or
      // while the reasons are not known yet.
      public static function mayPlay() : Boolean
      {
         return !squadSoldier() && (me == null || me._reasonsKnown && me._blocks == 0);
      }
      
      // Making a room: greyed under the maintenance rule only (a kit that
      // can not play is warned in the room), and until the reasons are known.
      public static function mayCreate() : Boolean
      {
         return !squadSoldier() && (me == null || me._reasonsKnown && (me._blocks & BLOCK_MAINTENANCE) == 0);
      }
      
      // Every reason that holds, a line each (the greyed buttons' tip).
      public static function reasons() : String
      {
         var lines:Array = [];
         if(squadSoldier())
         {
            lines.push(noStop(LocalizationData.getName("st_srp_rooms_code_17")));
         }
         if(me == null)
         {
            return lines.join("\n");
         }
         for each(var reason:Object in REASONS)
         {
            if((me._blocks & int(reason.bit)) == 0)
            {
               continue;
            }
            lines.push(noStop(LocalizationData.format(String(reason.key),Math.max(0,me._maintenanceMinutes))));
         }
         return lines.join("\n");
      }
      
      // A line each, no full stop at its end (the owner's of 2026-10-23).
      private static function noStop(text:String) : String
      {
         while(text.length > 0 && (text.charAt(text.length - 1) == "." || text.charAt(text.length - 1) == " "))
         {
            text = text.substr(0,text.length - 1);
         }
         return text;
      }
      
      // A tip over a greyed button (a disabled one takes no hover): the
      // game's tooltip, nested a Sprite deeper (a control
      // straight in a content Sprite may lose its mouse events to it). The
      // caller removes it with the holder.
      public static function reasonTip(parent:DisplayObjectContainer, x:Number, y:Number, w:Number, h:Number) : Sprite
      {
         var holder:Sprite = new Sprite();
         holder.x = x;
         holder.y = y;
         // Not known yet (or none): greyed, no tip.
         if(reasons() == "")
         {
            parent.addChild(holder);
            return holder;
         }
         var tip:ReasonsTip = new ReasonsTip();
         tip.graphics.beginFill(0,0.01);
         tip.graphics.drawRect(0,0,w,h);
         tip.graphics.endFill();
         holder.addChild(tip);
         parent.addChild(holder);
         tip.validateNow();
         tip.tooltipRendererName = "SrvProfileTipRendererStyled";
         tip.tipData = {"name":reasons()};
         return holder;
      }
      
      // The rooms' Join (a room of `maxLevel`; 0: any, -1: not known): no
      // reason holds, or only the kit's and the join popup can offer another
      // loadout that can play (the server's `presets::offer`): greyed
      // otherwise.
      public static function mayEnter(maxLevel:int) : Boolean
      {
         if(squadSoldier())
         {
            return false;
         }
         if(mayPlay())
         {
            return true;
         }
         if(!me._reasonsKnown || (me._blocks & BLOCK_MAINTENANCE) != 0)
         {
            return false;
         }
         var i:int = 0;
         while(i < PRESET_COUNT)
         {
            var preset:Object = me._presets[i];
            if(i != me._presetAt && preset.known && preset.level >= 0 && (maxLevel <= 0 || preset.level <= maxLevel))
            {
               return true;
            }
            i++;
         }
         return false;
      }
      
      // InventoryList.duplicates: a loadout uses `itemId` (the sale's question's rows).
      public static function inLoadout(itemId:uint) : Boolean
      {
         return me != null && int(me._presetUses[String(itemId)]) != 0;
      }

      // MessageAskSell: the question a sale of `itemId` asks first, "" when
      // no preset uses it (the owner's of 2026-10-23).
      public static function sellWarning(itemId:uint) : String
      {
         if(me == null)
         {
            return "";
         }
         var mask:int = int(me._presetUses[String(itemId)]);
         var items:Array = [];
         var n:int = 1;
         while(n <= PRESET_COUNT)
         {
            if((mask & 1 << n - 1) != 0)
            {
               items.push(loadoutName(n));
            }
            n++;
         }
         if(items.length == 0)
         {
            return "";
         }
         var last:String = String(items.pop());
         var used:String = items.length == 0 ? last : items.join(", ") + LocalizationData.getName("st_srp_loadout_sell_and") + last;
         return LocalizationData.format("st_srp_loadout_sell_used",used);
      }
      
      // The roman numerals of the five loadouts (ItemRendererInv's badge).
      private static const ROMAN:Array = ["I","II","III","IV","V"];
      
      // ItemRendererInv: the loadouts that use `itemId` (the list's U rows,
      // as the sale's question; the active one's too), in roman numerals:
      // "II", "I IV", a run of three or more joined ("I-V", "II-IV V").
      // "" when none does.
      public static function loadoutMark(itemId:uint) : String
      {
         if(me == null)
         {
            return "";
         }
         var mask:int = int(me._presetUses[String(itemId)]);
         var parts:Array = [];
         var n:int = 0;
         while(n < PRESET_COUNT)
         {
            if((mask & 1 << n) == 0)
            {
               n++;
               continue;
            }
            var last:int = n;
            while(last + 1 < PRESET_COUNT && (mask & 1 << last + 1) != 0)
            {
               last++;
            }
            if(last - n >= 2)
            {
               parts.push(ROMAN[n] + "-" + ROMAN[last]);
            }
            else
            {
               var k:int = n;
               while(k <= last)
               {
                  parts.push(ROMAN[k]);
                  k++;
               }
            }
            n = last + 1;
         }
         return parts.join(" ");
      }
      
      // The title bar's press area over the panel, the title's text (which
      // takes no press) above it, and the caret.
      private function makePresets() : void
      {
         var i:int = 0;
         while(i < PRESET_COUNT)
         {
            this._presets.push({
               "known":false,
               "saved":false,
               "level":-1,
               "build":0
            });
            i++;
         }
         this._titleCentre = this.labelText.x + this.labelText.width / 2;
         var format:TextFormat = this.labelText.length > 0 ? this.labelText.getTextFormat() : this.labelText.defaultTextFormat;
         this._presetFont = format.font;
         this._presetBold = format.bold;
         format.size = TITLE_SIZE;
         this.labelText.defaultTextFormat = format;
         this.labelText.setTextFormat(format);
         this.labelText.width = TITLE_TEXT_W;
         this.labelText.height = TITLE_TEXT_H;
         this.labelText.y = TITLE_TEXT_Y;
         this._titleX = this._titleCentre - TITLE_TEXT_W / 2;
         this.labelText.mouseEnabled = false;
         this._presetTitle = new Sprite();
         this._presetTitle.x = TITLE_X;
         this._presetTitle.y = TITLE_Y;
         // Alpha 0 is not hit-tested in Scaleform: 0.01.
         this._presetTitle.graphics.beginFill(0,0.01);
         this._presetTitle.graphics.drawRect(0,0,TITLE_W,TITLE_H);
         this._presetTitle.graphics.endFill();
         this._presetTitle.mouseChildren = false;
         this._presetGlow = new Shape();
         this._presetTitle.addChild(this._presetGlow);
         this._presetCaret = new Shape();
         this._presetTitle.addChild(this._presetCaret);
         // On top of the panel, the text above it.
         addChild(this._presetTitle);
         setChildIndex(this.labelText,numChildren - 1);
         this._presetTitle.addEventListener(MouseEvent.ROLL_OVER,this.onPresetOver);
         this._presetTitle.addEventListener(MouseEvent.ROLL_OUT,this.onPresetOut);
         // On the panel, not the bar: a press Scaleform gives the panel
         // itself (scaleform-movie-pitfalls) is found by its point.
         addEventListener(MouseEvent.MOUSE_DOWN,this.onPanelPress);
         addEventListener(Event.REMOVED_FROM_STAGE,this.onPresetsGone);
         addEventListener(ComponentEvent.HIDE,this.onPresetsGone);
         SkillBuilds.ask = this.askSkillBuild;
         SkillBuilds.askIcon = this.askSkillIcon;
         this.showPresetTitle();
         this._presetsRetry = new Timer(2000,0);
         this._presetsRetry.addEventListener(TimerEvent.TIMER,this.onPresetsRetry);
         this._presetsRetry.start();
         this.askPresets();
      }
      
      // RoomsWindow.playEnabled: the game's first word on Play, the lobby
      // live; the fallback counts from here (the asks while the movie loads
      // are lost), and an ask goes now.
      public static function lobbyLive() : void
      {
         if(me == null || me._reasonsFallback != null)
         {
            return;
         }
         me._reasonsFallback = new Timer(REASONS_FALLBACK_MS,1);
         me._reasonsFallback.addEventListener(TimerEvent.TIMER_COMPLETE,me.onReasonsFallback);
         me._reasonsFallback.start();
         me.askPresets();
         // the items' and loadouts' names (item-names.md): srp sends them at the sign-in, which a
         // movie started since did not see
         me.askServer(ItemNames.OWN);
      }
      
      // StatusPanel: Play greyed from its start until the reasons are known.
      public static function reasonsKnown() : Boolean
      {
         return me != null && me._reasonsKnown;
      }
      
      // No list in REASONS_FALLBACK_MS: the buttons lit (none greyed for
      // ever); the server's doors still refuse what may not go in.
      private function onReasonsFallback(e:TimerEvent) : void
      {
         if(this._reasonsKnown)
         {
            return;
         }
         this._reasonsKnown = true;
         if(RoomsWindow.me != null)
         {
            RoomsWindow.me.kitsChanged();
         }
      }
      
      private function onPresetsRetry(e:TimerEvent) : void
      {
         if(this._presetsSeen)
         {
            this._presetsRetry.stop();
            return;
         }
         this._presetsAskedAt = getTimer();
         this.askServer(PRESETS_FIRST);
      }
      
      // "Loadout 2 · Lvl. 3": the name, then the level (the list's rows name the skill build too).
      private function presetLabel(i:int) : String
      {
         var detail:String = this.presetGear(i);
         return this.presetName(i) + (detail != "" ? " · " + detail : "");
      }
      
      private function presetName(i:int) : String
      {
         return loadoutName(i + 1);
      }

      // A loadout's name (1 to 5) wherever the lobby names one: the player's own
      // (ItemNames.loadoutName, item-names.md), else its stock name.
      public static function loadoutName(number:int) : String
      {
         var own:String = ItemNames.loadoutName(number);
         return own != null ? own : stockLoadoutName(number);
      }

      // "Loadout 3": players see "Loadout", never "preset" (the owner's of 2026-10-23;
      // presets.md has the table).
      private static function stockLoadoutName(number:int) : String
      {
         return LocalizationData.getName("st_srp_loadout_title") + " " + number;
      }

      // ItemNames.loadoutListener: the title and the open list show the names as they are now.
      private function onLoadoutNames(loadouts:Array) : void
      {
         this.showPresetTitle();
         if(this._presetList != null)
         {
            this.fillPresetRows();
         }
      }

      // The profiles' rename window for the loadout at `i`, its name shown at Accept
      // (ItemNames.renameLoadout). Empty is its stock name again, once it has one of its own.
      private function renamePreset(i:int) : void
      {
         this.closePresetList();
         var number:int = i + 1;
         var custom:String = ItemNames.loadoutName(number);
         Message.showMessage("rename",{
            windowLabel:LocalizationData.getName("change"),
            acceptLabel:LocalizationData.getName("ok"),
            cancelLabel:LocalizationData.getName("cancel"),
            defaultText:stockLoadoutName(number),
            currentName:custom == null ? "" : custom,
            allowEmpty:custom != null,
            accept:function(text:String):void
            {
               ItemNames.renameLoadout(number,text);
            }
         });
      }

      // A row's rename icon, at its left end and middle (fillPresetRows moves it after the name).
      private function rowRenameIcon() : Sprite
      {
         var button:DisplayObject = new BtnRenameProfile();
         var icon:Sprite = new Sprite();
         icon.addChild(button);
         icon.mouseEnabled = false;
         icon.mouseChildren = false;
         var bounds:Rectangle = button.getBounds(icon);
         if(bounds.height > RENAME_H)
         {
            button.scaleX = button.scaleY = RENAME_H / bounds.height;
            bounds = button.getBounds(icon);
         }
         button.x -= bounds.left;
         button.y -= bounds.top + bounds.height / 2;
         icon.y = ROW_H / 2;
         icon.alpha = 0.5;
         return icon;
      }

      // The rename icon of the row at `i` (the harness's too).
      public function presetRenameIcon(i:int) : Sprite
      {
         var row:Sprite = i >= 0 && i < this._presetRows.length ? this._presetRows[i] as Sprite : null;
         return row == null ? null : row.getChildAt(3) as Sprite;
      }

      // Whether a stage point is on the rename icon of the row at `i`.
      private function onPresetRename(i:int, stageX:Number, stageY:Number) : Boolean
      {
         var icon:Sprite = this.presetRenameIcon(i);
         return icon != null && icon.hitTestPoint(stageX,stageY,false);
      }
      
      // The level (or why there is none), then the loadout's skill build ("": not known yet).
      private function presetDetail(i:int) : String
      {
         var detail:String = this.presetGear(i);
         if(detail == "")
         {
            return "";
         }
         return detail + " · " + LocalizationData.getName("st_srp_skill_build") + " " + (this.presetBuild(i) + 1);
      }

      // The loadout's skill build; the active loadout's as the skills window shows it (a build tab
      // clicked shows at once, SkillBuilds.shown).
      private function presetBuild(i:int) : int
      {
         return i == this._presetAt && SkillBuilds.known ? SkillBuilds.shown() : int(this._presets[i].build);
      }

      // The level, or why there is none ("": not known yet).
      private function presetGear(i:int) : String
      {
         var preset:Object = this._presets[i];
         if(!preset.known)
         {
            return "";
         }
         if(!preset.saved)
         {
            return LocalizationData.getName("st_srp_loadout_empty");
         }
         if(preset.level < 0)
         {
            return LocalizationData.getName("st_srp_loadout_unfit");
         }
         // The kit tabs' own word ("Lvl.").
         return LocalizationData.getName("clan_players_level_label") + " " + Util.equipmentLevel(preset.level);
      }
      
      // The preset the title names: the one chosen while unanswered.
      private function presetShown() : int
      {
         return this._presetPending >= 0 ? this._presetPending : this._presetAt;
      }
      
      // The title: the panel's name until the server's first list, then the
      // active preset with a caret, the two centred in the bar together.
      private function showPresetTitle() : void
      {
         if(this._presetTitle == null)
         {
            this.labelText.text = LocalizationData.getName("paperdoll_label");
            return;
         }
         var ready:Boolean = this._presetsSeen;
         this.labelText.text = ready ? this.presetLabel(this.presetShown()) : LocalizationData.getName("paperdoll_label");
         var shift:Number = ready ? (CARET_GAP + CARET_W) / 2 : 0;
         this.labelText.x = this._titleX - shift;
         this._presetCaret.visible = ready;
         this._presetCaret.x = this._titleCentre - shift + this.labelText.textWidth / 2 + CARET_GAP - TITLE_X;
         this._presetCaret.y = Math.round(TITLE_H / 2 - CARET_H / 2 + 2);
         this._presetTitle.buttonMode = ready && !this._presetsLocked;
         this.drawPresetTitle();
      }
      
      // Over, lightened as a row of the list; open, with a 1 px outline at
      // 10 % (the lobby's selected option row).
      private function drawPresetTitle() : void
      {
         if(this._presetTitle == null)
         {
            return;
         }
         var open:Boolean = this._presetList != null;
         var live:Boolean = this._presetsSeen && !this._presetsLocked;
         var g:Graphics = this._presetGlow.graphics;
         g.clear();
         if(live && (open || this._presetHover))
         {
            g.beginFill(16777215,HOVER_ALPHA);
            g.drawRect(0,0,TITLE_W,TITLE_H);
            g.endFill();
         }
         if(live && open)
         {
            g.beginFill(16777215,0.1);
            g.drawRect(0,0,TITLE_W,1);
            g.drawRect(0,TITLE_H - 1,TITLE_W,1);
            g.drawRect(0,1,1,TITLE_H - 2);
            g.drawRect(TITLE_W - 1,1,1,TITLE_H - 2);
            g.endFill();
         }
         // The caret: down, up while the list is open; the title's colour.
         var c:Graphics = this._presetCaret.graphics;
         c.clear();
         c.beginFill(this.labelText.textColor,live ? 1 : 0.35);
         if(open)
         {
            c.moveTo(0,CARET_H);
            c.lineTo(CARET_W,CARET_H);
            c.lineTo(CARET_W / 2,0);
            c.lineTo(0,CARET_H);
         }
         else
         {
            c.moveTo(0,0);
            c.lineTo(CARET_W,0);
            c.lineTo(CARET_W / 2,CARET_H);
            c.lineTo(0,0);
         }
         c.endFill();
      }
      
      private function onPresetOver(e:MouseEvent) : void
      {
         this._presetHover = true;
         this.drawPresetTitle();
      }
      
      private function onPresetOut(e:MouseEvent) : void
      {
         this._presetHover = false;
         this.drawPresetTitle();
      }
      
      // A press on the title opens or closes the list.
      private function onPanelPress(e:MouseEvent) : void
      {
         if(this._presetTitle == null || e.target != this && e.target != this._presetTitle)
         {
            return;
         }
         if(this._presetTitle.hitTestPoint(e.stageX,e.stageY,false))
         {
            if(this._presetList != null)
            {
               this.closePresetList();
            }
            else
            {
               this.openPresetList();
            }
         }
      }
      
      // The row under a stage point chosen (a press given to the list itself:
      // scaleform-movie-pitfalls; one given to the transient layer's holder comes
      // to the list too, Transient.onHolderPress).
      private function choosePresetAt(stageX:Number, stageY:Number) : void
      {
         var i:int = 0;
         while(i < this._presetRows.length)
         {
            var row:DisplayObject = this._presetRows[i] as DisplayObject;
            if(row.hitTestPoint(stageX,stageY,false))
            {
               if(this.onPresetRename(i,stageX,stageY))
               {
                  this.renamePreset(i);
               }
               else
               {
                  this.choosePreset(i);
               }
               return;
            }
            i++;
         }
      }
      
      // The list under the title, its width, five rows, the active one
      // marked (see ROW_H).
      private function openPresetList() : void
      {
         if(this._presetList != null || !this._presetsSeen || this._presetsLocked || stage == null)
         {
            return;
         }
         var list:Sprite = new Sprite();
         list.x = TITLE_X;
         list.y = TITLE_Y + TITLE_H;
         var g:Graphics = list.graphics;
         g.beginFill(2039840,0.6);
         g.drawRect(0,0,TITLE_W,PRESET_COUNT * ROW_H + 2);
         g.endFill();
         g.beginFill(197636,0.97);
         g.drawRect(1,1,TITLE_W - 2,PRESET_COUNT * ROW_H);
         g.endFill();
         this._presetRows = [];
         this._presetRowOver = -1;
         this._presetRowDown = -1;
         var i:int = 0;
         while(i < PRESET_COUNT)
         {
            var row:Sprite = new Sprite();
            row.x = 1;
            row.y = 1 + i * ROW_H;
            row.name = String(i);
            row.buttonMode = true;
            row.mouseChildren = false;
            row.addChild(this.rowText());
            row.addChild(this.rowText());
            var cell:Sprite = new Sprite();
            cell.x = TITLE_W - 2 - ROW_PAD - ROW_ICON / 2;
            cell.y = ROW_H / 2;
            row.addChild(cell);
            row.addChild(this.rowRenameIcon());
            row.addEventListener(MouseEvent.ROLL_OVER,this.onPresetRowOver);
            row.addEventListener(MouseEvent.ROLL_OUT,this.onPresetRowOut);
            row.addEventListener(MouseEvent.MOUSE_DOWN,this.onPresetRowDown);
            row.addEventListener(MouseEvent.MOUSE_UP,this.onPresetRowUp);
            row.addEventListener(MouseEvent.CLICK,this.onPresetRow);
            list.addChild(row);
            this._presetRows.push(row);
            i++;
         }
         list.addEventListener(MouseEvent.MOUSE_DOWN,this.onPresetListPress);
         this._presetList = list;
         this.fillPresetRows();
         addChild(list);
         this.drawPresetTitle();
         // a transient window (Transient, docs/notes/transient-windows.md): a press outside the
         // list and the title, Esc or a window opening closes it with no change
         Transient.open(list,this._presetTitle,this.closePresetList);
      }
      
      private function rowText() : TextField
      {
         var field:TextField = new TextField();
         field.defaultTextFormat = new TextFormat(this._presetFont,ROW_SIZE,16777215,this._presetBold);
         field.embedFonts = true;
         field.selectable = false;
         field.mouseEnabled = false;
         field.multiline = false;
         field.wordWrap = false;
         field.y = Math.round((ROW_H - ROW_SIZE * 1.22 - 4) / 2);
         field.height = ROW_SIZE * 1.22 + 6;
         return field;
      }
      
      // The rows' texts and looks, as the presets now are.
      private function fillPresetRows() : void
      {
         var i:int = 0;
         while(i < this._presetRows.length)
         {
            var row:Sprite = this._presetRows[i] as Sprite;
            var active:Boolean = i == this.presetShown();
            var nameField:TextField = row.getChildAt(0) as TextField;
            var detailField:TextField = row.getChildAt(1) as TextField;
            nameField.text = this.presetName(i);
            nameField.textColor = active ? 16777215 : RoomsLook.LIGHT;
            nameField.x = ROW_PAD;
            nameField.width = nameField.textWidth + 8;
            this.presetRenameIcon(i).x = ROW_PAD + nameField.textWidth + 4 + RENAME_GAP;
            detailField.text = this.presetDetail(i);
            detailField.textColor = active ? RoomsLook.LIGHT : RoomsLook.GREY;
            detailField.width = detailField.textWidth + 8;
            detailField.x = TITLE_W - 2 - ROW_PAD - ROW_ICON - ROW_ICON_GAP - detailField.textWidth - 4;
            var cell:Sprite = row.getChildAt(2) as Sprite;
            while(cell.numChildren > 0)
            {
               cell.removeChildAt(0);
            }
            var icon:DisplayObject = this._presets[i].known ? SkillBuilds.buildIcon(this.presetBuild(i),ROW_ICON) : null;
            if(icon != null)
            {
               icon.alpha = active ? 1 : 0.7;
               cell.addChild(icon);
            }
            this.drawPresetRow(i);
            i++;
         }
      }
      
      private function drawPresetRow(i:int) : void
      {
         var row:Sprite = this._presetRows[i] as Sprite;
         var w:Number = TITLE_W - 2;
         var g:Graphics = row.graphics;
         g.clear();
         // Alpha 0 is not hit-tested in Scaleform: 0.01.
         g.beginFill(0,0.01);
         g.drawRect(0,0,w,ROW_H);
         g.endFill();
         if(i == this.presetShown())
         {
            g.beginFill(3943440,0.6);
            g.drawRect(0,0,w,ROW_H);
            g.endFill();
            g.beginFill(RoomsLook.GOLD,1);
            g.drawRect(0,0,3,ROW_H);
            g.endFill();
         }
         this.presetRenameIcon(i).alpha = i == this._presetRowOver ? 1 : 0.5;
         if(i == this._presetRowDown || i == this._presetRowOver)
         {
            g.beginFill(16777215,i == this._presetRowDown ? PRESS_ALPHA : HOVER_ALPHA);
            g.drawRect(0,0,w,ROW_H);
            g.endFill();
         }
         if(i < PRESET_COUNT - 1)
         {
            g.beginFill(1976368,1);
            g.drawRect(0,ROW_H - 1,w,1);
            g.endFill();
         }
      }
      
      private function presetRowOf(e:MouseEvent) : int
      {
         var row:Sprite = e.currentTarget as Sprite;
         return row != null ? int(row.name) : -1;
      }
      
      private function onPresetRowOver(e:MouseEvent) : void
      {
         this._presetRowOver = this.presetRowOf(e);
         this.redrawPresetRows();
      }
      
      private function onPresetRowOut(e:MouseEvent) : void
      {
         var at:int = this.presetRowOf(e);
         if(this._presetRowOver == at)
         {
            this._presetRowOver = -1;
         }
         if(this._presetRowDown == at)
         {
            this._presetRowDown = -1;
         }
         this.redrawPresetRows();
      }
      
      private function onPresetRowDown(e:MouseEvent) : void
      {
         this._presetRowDown = this.presetRowOf(e);
         this.redrawPresetRows();
      }
      
      private function onPresetRowUp(e:MouseEvent) : void
      {
         this._presetRowDown = -1;
         this.redrawPresetRows();
      }
      
      private function redrawPresetRows() : void
      {
         var i:int = 0;
         while(i < this._presetRows.length)
         {
            this.drawPresetRow(i);
            i++;
         }
      }
      
      // A press Scaleform gives the list itself, not the row under it.
      private function onPresetListPress(e:MouseEvent) : void
      {
         if(e.target == this._presetList)
         {
            this.choosePresetAt(e.stageX,e.stageY);
         }
      }
      
      private function closePresetList() : void
      {
         if(this._presetList == null)
         {
            return;
         }
         var list:Sprite = this._presetList;
         this._presetList = null;
         Transient.closed(list);
         for each(var row:Sprite in this._presetRows)
         {
            row.removeEventListener(MouseEvent.ROLL_OVER,this.onPresetRowOver);
            row.removeEventListener(MouseEvent.ROLL_OUT,this.onPresetRowOut);
            row.removeEventListener(MouseEvent.MOUSE_DOWN,this.onPresetRowDown);
            row.removeEventListener(MouseEvent.MOUSE_UP,this.onPresetRowUp);
            row.removeEventListener(MouseEvent.CLICK,this.onPresetRow);
         }
         this._presetRows = [];
         this._presetRowOver = -1;
         this._presetRowDown = -1;
         list.removeEventListener(MouseEvent.MOUSE_DOWN,this.onPresetListPress);
         if(list.parent != null)
         {
            list.parent.removeChild(list);
         }
         this.drawPresetTitle();
      }
      
      // The panel hidden (another window) or gone closes the list.
      private function onPresetsGone(e:Event) : void
      {
         this._presetHover = false;
         this.closePresetList();
      }
      
      private function onPresetRow(e:MouseEvent) : void
      {
         e.stopPropagation();
         var at:int = this.presetRowOf(e);
         if(this.onPresetRename(at,e.stageX,e.stageY))
         {
            this.renamePreset(at);
            return;
         }
         this.choosePreset(at);
      }
      
      // A preset picked: it becomes the active one (its kits put on). The
      // title names it at once; the server's answer settles it.
      private function choosePreset(at:int) : void
      {
         this.closePresetList();
         if(this._presetsLocked || at < 0 || at >= PRESET_COUNT || at == this.presetShown())
         {
            return;
         }
         this._presetPending = at;
         this._presetPendingAt = getTimer();
         this.showPresetTitle();
         this.askServer(PRESET_CHOOSE + at + 1);
      }
      
      private function lockPresets(locked:Boolean) : void
      {
         this._presetsLocked = locked;
         if(UpgradeWindow.instance != null)
         {
            UpgradeWindow.instance.keepNeededParts();
         }
         if(locked)
         {
            this.closePresetList();
         }
         if(this._presetTitle != null)
         {
            this.showPresetTitle();
         }
      }
      
      // The list now, at most every 2 s (an account pushed asks for it).
      // An ask within the 2 s is not dropped: one ask goes at the window's
      // end (one waiting at most), so the list follows the last change.
      private function askPresets() : void
      {
         var since:int = getTimer() - this._presetsAskedAt;
         if(since < 2000)
         {
            if(this._presetsLater == null)
            {
               this._presetsLater = new Timer(2000 - since,1);
               this._presetsLater.addEventListener(TimerEvent.TIMER_COMPLETE,this.onPresetsLater);
               this._presetsLater.start();
            }
            return;
         }
         this._presetsAskedAt = getTimer();
         this.askServer(PRESETS_FIRST);
      }
      
      // A maintenance planned: the list again every minute (its minutes, and
      // its reason from 30 on).
      private function watchMaintenance() : void
      {
         if(this._maintenanceMinutes < 0)
         {
            if(this._maintenanceWatch != null)
            {
               this._maintenanceWatch.stop();
            }
            return;
         }
         if(this._maintenanceWatch == null)
         {
            this._maintenanceWatch = new Timer(60000,0);
            this._maintenanceWatch.addEventListener(TimerEvent.TIMER,this.onMaintenanceWatch);
         }
         if(!this._maintenanceWatch.running)
         {
            this._maintenanceWatch.start();
         }
      }
      
      private function onMaintenanceWatch(e:TimerEvent) : void
      {
         this.askPresets();
      }
      
      private function onPresetsLater(e:TimerEvent) : void
      {
         this._presetsLater.removeEventListener(TimerEvent.TIMER_COMPLETE,this.onPresetsLater);
         this._presetsLater = null;
         this.askPresets();
      }
      
      // The skills window's build tab (SkillBuilds.choose): the active loadout carries build n.
      private function askSkillBuild(build:int) : void
      {
         this.askServer(SKILL_BUILD_BASE + build + 1);
      }

      // The skills window's icon picker (SkillBuilds.pickIcon): build n named by skill s's icon.
      private function askSkillIcon(build:int, skill:int) : void
      {
         this.askServer(SKILL_ICON_BASE + (build + 1) * 1000 + skill);
      }

      // srp's own request at a reserved start of the ranking's (the presets', a mark). Outside the
      // game (Ruffle) the call throws: nothing is sent.
      private function askServer(start:int) : void
      {
         try
         {
            exe("request_players_range",start,1);
         }
         catch(e:Error)
         {
         }
      }
      
      // `K;<kit id>:<container>:<weapon>,...`, the account's kits in order: each kit's perk slots
      // (PerkSlotMark's states, a perk each; 0 without the skill), told to the paper doll for the
      // kit shown.
      // The perk switch's transition (PerkSwitch.step) and what it says to do, in one go: the
      // accounts held drawn, then srp's perk states told, so the kit is drawn old or new, never
      // half of each.
      private function perkStep(event:int, value:*) : Object
      {
         if(this._perkSwitch == null)
         {
            this._perkSwitch = new PerkSwitch(this.sendPerk);
         }
         var out:Object = this._perkSwitch.step(event,value);
         // srp's accounts, then its states (of the kit they show), then the paper doll drawn now:
         // one pass, so no frame shows the new counts with the old states or the other way round.
         for each(var fill:Object in out.fills)
         {
            this.drawParts(this._guesses.server(Guesses.KIT,fill),true);
         }
         if(out.tell)
         {
            this.tellPerkSlots();
         }
         if((out.tell || out.fills.length > 0) && profileItems is UIComponent)
         {
            (profileItems as UIComponent).validateNow();
         }
         return out;
      }

      // The perk switch's own sender, the harness's to replace.
      public function get perkSwitch() : PerkSwitch
      {
         if(this._perkSwitch == null)
         {
            this._perkSwitch = new PerkSwitch(this.sendPerk);
         }
         return this._perkSwitch;
      }

      private function sendPerk(request:int) : void
      {
         this.askServer(PERK_BASE + request);
      }

      private function takePerks(row:String, answer:int) : void
      {
         var kits:Array = [];
         for each(var entry:String in row.split(","))
         {
            var fields:Array = entry.split(":");
            if(fields.length == 3)
            {
               kits.push([uint(fields[0]),[int(fields[1]),int(fields[2])]]);
            }
         }
         this._perks = kits;
         this.perkStep(PerkSwitch.LIST,answer);
      }

      private function takeQuickKeys(row:String) : void
      {
         var kits:Array = [];
         for each(var entry:String in row.split(","))
         {
            var fields:Array = entry.split(":");
            var order:Array = fields.length == 2 ? QuickOrder.ofCode(Number(fields[1])) : null;
            if(order != null)
            {
               kits.push([uint(fields[0]),order]);
            }
         }
         this._quickKeys = kits;
         this.tellQuickKeys(uint(_profileId));
      }

      // Kit `kit`'s quick keys to the paper doll, with how to set others (srp's place of the kit
      // among the account's: its `Q` row's order).
      private function tellQuickKeys(kit:uint) : void
      {
         var doll:PaperDollBase = profileItems as PaperDollBase;
         if(doll == null)
         {
            return;
         }
         for(var at:int = 0; at < this._quickKeys.length; at++)
         {
            if(this._quickKeys[at][0] == kit)
            {
               doll.quickKeys(this._quickKeys[at][1],this.quickKeysAsker(at,kit));
               return;
            }
         }
         doll.quickKeys(null,null);
      }

      // Asks srp to keep `code` as the kit's quick keys (answered with the list, its `Q` row), and
      // holds it as the kit's meanwhile.
      private function quickKeysAsker(at:int, kit:uint) : Function
      {
         var self:LocalPlayerProfile = this;
         return function(code:Number):void
         {
            var order:Array = QuickOrder.ofCode(code);
            if(order == null)
            {
               return;
            }
            for each(var held:Array in self._quickKeys)
            {
               if(held[0] == kit)
               {
                  held[1] = order;
               }
            }
            self.askServer(QUICK_KEYS_BASE + at * QUICK_KEYS_KIT + int(code));
         };
      }

      // The kit shown's perk slots to its paper doll, with how to ask for others.
      private function tellPerkSlots() : void
      {
         var doll:LocalPaperDoll = profileItems as LocalPaperDoll;
         if(doll == null)
         {
            return;
         }
         var at:int = this.perkKit();
         doll.perkSlots(uint(_profileId),at >= 0 ? this._perks[at][1] : [PerkSlotMark.NONE,PerkSlotMark.NONE],this.askPerkSlot);
      }

      // The kit shown's place among the account's kits (the `K` row's order); -1: not listed.
      private function perkKit() : int
      {
         var i:int = 0;
         while(i < this._perks.length)
         {
            if(this._perks[i][0] == uint(_profileId))
            {
               return i;
            }
            i++;
         }
         return -1;
      }

      // A click on a perk's slot: the kit shown's made `state` (PERK_BASE + kit x 10 + perk x 2 +
      // state), answered with the account and the list.
      // Whether it was asked: one switch at a time (PerkSwitch); none for a kit not listed.
      private function askPerkSlot(perk:int, state:int) : Boolean
      {
         var at:int = this.perkKit();
         if(at < 0 || !this.perkStep(PerkSwitch.ASK,{
            "request":at * 10 + perk * 2 + state,
            "kit":uint(_profileId)
         }).accepted)
         {
            return false;
         }
         // No answer in time: what is held is drawn.
         if(this._perkWait == null)
         {
            this._perkWait = new Timer(PerkSwitch.WAIT_MS,1);
            this._perkWait.addEventListener(TimerEvent.TIMER_COMPLETE,this.onPerkWait);
         }
         this._perkWait.reset();
         this._perkWait.start();
         return true;
      }

      private function onPerkWait(e:TimerEvent) : void
      {
         this.perkStep(PerkSwitch.TIMEOUT,null);
      }

      // `P2;L;<done>;<preset>;<active>;<blocks>;<minutes>`, then `<preset>;<saved>;<level>`
      // each, then the `K;` row (takePerks), then `U;<item id>:<presets>,...` rows.
      private function takePresets(rows:Array) : void
      {
         var head:Array = String(rows[0].nickname).split(";");
         if(head[0] != "P2" || head[1] != "L")
         {
            return;
         }
         var active:int = int(head[4]) - 1;
         this._blocks = int(head[5]);
         this._reasonsKnown = true;
         this._maintenanceMinutes = head.length > 6 ? int(head[6]) : -1;
         this.watchMaintenance();
         if(active >= 0 && active < PRESET_COUNT)
         {
            this._presetAt = active;
         }
         var uses:Object = {};
         var buildRows:Array = [];
         var i:int = 1;
         while(i < rows.length)
         {
            var name:String = String(rows[i].nickname);
            if(name.indexOf("U;") == 0)
            {
               var entries:Array = name.substr(2).split(",");
               var k:int = 0;
               while(k < entries.length)
               {
                  var pair:Array = String(entries[k]).split(":");
                  if(pair.length == 2)
                  {
                     uses[String(uint(pair[0]))] = int(pair[1]);
                  }
                  k++;
               }
               i++;
               continue;
            }
            if(name.indexOf(SKILL_BUILD_ROW) == 0 || name.indexOf(SET_RANKS_ROW) == 0 || name.indexOf(SET_POINTS_ROW) == 0)
            {
               buildRows.push(name);
               i++;
               continue;
            }
            if(name.indexOf(QUICK_KEYS_ROW) == 0)
            {
               this.takeQuickKeys(name.substr(QUICK_KEYS_ROW.length));
               i++;
               continue;
            }
            if(name.indexOf(PERKS_ROW) == 0)
            {
               // A perk switch's answer (`done` 3 set, 4 refused) names its request in `preset`.
               var perkDone:int = int(head[2]);
               this.takePerks(name.substr(PERKS_ROW.length),perkDone == PERK_SET || perkDone == PERK_REFUSED ? int(head[3]) : -1);
               i++;
               continue;
            }
            var f:Array = name.split(";");
            var at:int = int(f[0]) - 1;
            if(at >= 0 && at < PRESET_COUNT && f.length >= 3)
            {
               this._presets[at] = {
                  "known":true,
                  "saved":f[1] == "1",
                  "level":int(f[2]),
                  "build":(f.length > 3 ? int(f[3]) - 1 : 0)
               };
            }
            i++;
         }
         // The skills window's builds: the active loadout's, each build's ranks, the answer to a tab.
         var answered:int = int(head[2]);
         SkillBuilds.take(SkillBuilds.parseRows(buildRows),int(this._presets[this._presetAt].build),answered,int(head[3]) - 1);
         // The inventory's loadout badges follow (ItemRendererInv): the tiles of the items whose
         // uses, as shown, changed drawn again.
         this._usesServer = uses;
         var badges:Array = this.showUses();
         if(this._playerInventory != null)
         {
            this._playerInventory.redrawItems(badges,false);
         }
         this._presetsSeen = true;
         if(this._presetsRetry != null)
         {
            this._presetsRetry.stop();
         }
         var done:int = int(head[2]);
         // A choice's answer (or one never coming) ends the choice shown.
         if(done == PRESET_CHOSEN || done == PRESET_REFUSED || getTimer() - this._presetPendingAt > PRESET_PENDING_MS)
         {
            this._presetPending = -1;
         }
         this.showPresetTitle();
         if(RoomsWindow.me != null)
         {
            RoomsWindow.me.kitsChanged();
         }
         if(this._presetList != null)
         {
            this.fillPresetRows();
         }
         // A slot whose item is gone is just empty: no word of it (the
         // owner's of 2026-10-23).
         if(done == PRESET_REFUSED)
         {
            Message.showMessage("ok",LocalizationData.getName("st_srp_loadout_refused"));
         }
      }
   }
}
