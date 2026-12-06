package survarium.paperdoll
{
   import survarium.constants.ProfileSlot;
   import survarium.constants.QuickSlotSize;
   import flash.events.Event;
   import flash.display.DisplayObject;
   import flash.events.MouseEvent;
   import flash.geom.Point;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.controls.ToolTip;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IDataProvider;
   import scaleform.clik.interfaces.IListItemRenderer;
   import survarium.controls.ItemRendererQSlot;
   import survarium.controls.PlayerInfo;
   import survarium.controls.PocketRules;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.interfaces.IPaperDoll;
   import survarium.interfaces.IPaperDollSlot;
   import survarium.constants.SuperCategory;
   import survarium.player.MatchEffects;
   
   public class PaperDollBase extends UIComponent implements IPaperDoll
   {
      
      public static const PAPERDOLL_UPDATED:String = "paperDollUpdated";
      
      // meaning unknown: the slot getSlotByName gives for a name it does not know (ProfileSlot.MASK's place)
      private static const UNKNOWN_NAME_SLOT:int = 1;
      
      protected static var _slotNames:Array = ["slotHead","slotMask","slotBody","slotBack","slotLegs","slotArms","slotFoot","slotWpn1","slotWpn1A1","slotWpn1A2","slotWpn2","slotWpn2A1","slotWpn2A2","slotQck1","slotQck2","slotQck3","slotQck4","slotQck5","slotQck6","slotWpn5","slotWpn6","slotWpn7","slotWpn8"];
      
      protected var _slots:Array = [];
      
      protected var _dataProvider:IDataProvider;
      
      protected var _slotTypes:Array = ["head","mask","torso","back","legs","hands","foot","weapon","ammo","ammo","weapon","ammo","ammo","slot","slot","slot","slot","slot","slot"];
      
      protected var _slotLabels:Array = ["filter_helmet","filter_mask","filter_body_armor","filter_rig","filter_pants","filter_gloves","filter_boots","pd_weapon","pd_ammo","pd_ammo","pd_weapon","pd_ammo","pd_ammo","pd_artifact","pd_artifact","pd_artifact","pd_artifact","pd_artifact","pd_artifact","pd_ammo","pd_ammo","pd_ammo","pd_ammo"];
      
      // The six quick keys' texts: each the key bound to its quick use ({QUICK_USE_n}, exe patch 212).
      private static const QUICK_KEYS:Array = ["st_srp_quick_key_1","st_srp_quick_key_2","st_srp_quick_key_3","st_srp_quick_key_4","st_srp_quick_key_5","st_srp_quick_key_6"];

      // Physical pockets opened by gear and skills, including empty pockets.
      protected var _slotsN:int = 0;

      // The kit's artifact slots, as the exe gives them; _containers of them are shown.
      protected var _slotsA:int = 0;

      // The oxygen tank the kit wears (the back slot's item), or null.
      protected var _tank:ItemData;

      protected var _firstContainer:int;
      protected var _shownPlaces:int;

      // The kit's quick keys (QuickOrder: six place codes, key 1 first), as srp keeps them; the
      // game's own order until told (quickKeys). `_quickAsk(code)` sends a new one: only the
      // player's own kit has it (null: the keys are shown, not picked).
      protected var _quickOrder:Array = QuickOrder.none();

      protected var _quickAsk:Function;

      // The places that have a key, in the game's order (their codes), and the slot of each.
      protected var _present:Array = [];

      protected var _presentSlots:Array = [];

      protected var _picker:QuickKeyPicker;

      // The pockets of the kit shown when it is another player's (the information window,
      // showKitPockets); null for the player's own, whose quick slots read PlayerInfo.pockets as they draw.
      protected var _kitPockets:PocketRules;

      // What each cell was drawn with: its item (the same object while the item shows the same,
      // LocalPlayerProfile.createItem), whether it is open, and a pocket's rules (its units are
      // drawn from them). A cell is drawn again only when one of them differs
      // (lobby-prediction.md, "A kit change draws what differs").
      private var _cellItems:Array = [];

      private var _cellOpen:Array = [];

      private var _cellPockets:Array = [];
      
      public function PaperDollBase()
      {
         super();
      }
      
      override protected function initialize() : void
      {
         super.initialize();
         _slots = [];
         tabEnabled = tabChildren = false;
      }
      
      public function get dataProvider() : IDataProvider
      {
         return this._dataProvider;
      }
      
      public function set dataProvider(value:IDataProvider) : void
      {
         if(this._dataProvider == value)
         {
            return;
         }
         if(this._dataProvider != null)
         {
            this._dataProvider.removeEventListener(Event.CHANGE,this.handleDataChange,false);
         }
         _dataProvider = value;
         if(this._dataProvider == null)
         {
            return;
         }
         this._dataProvider.addEventListener(Event.CHANGE,this.handleDataChange,false,0,true);
         invalidateData();
      }
      
      public function getSlotAt(value:int) : IPaperDollSlot
      {
         return this._slots[value];
      }
      
      public function getSlotByName(value:String) : int
      {
         var index:int = _slotNames.indexOf(value);
         if(index == -1)
         {
            index = UNKNOWN_NAME_SLOT;
         }
         return this._dataProvider[index];
      }
      
      override public function toString() : String
      {
         return "[PaperDollBase " + name + "]";
      }
      
      public function openSlots(slotsN:int, slotsA:int) : void
      {
         _slotsN = ProfileSlot.pocketCount(slotsN);
         _slotsA = Math.max(0,slotsA);
         invalidateData();
      }
      
      // The pockets of another player's kit, before its items (the information window).
      public function showKitPockets(rules:PocketRules) : void
      {
         this._kitPockets = rules;
         invalidateData();
      }

      // The kit's quick keys `order` (srp's, QuickOrder), and how to ask for others (none: shown only).
      public function quickKeys(order:Array, ask:Function) : void
      {
         this._quickOrder = order != null ? order : QuickOrder.none();
         this._quickAsk = ask;
         invalidateData();
      }

      // A place's key badge clicked: the key picker under it (the player's own kit only).
      protected function onQuickKeyClick(e:Event) : void
      {
         var slot:ItemDragSlot = e.target as ItemDragSlot;
         var at:int = this._presentSlots.indexOf(slot);
         if(slot == null || at < 0 || this._quickAsk == null)
         {
            return;
         }
         this.closePicker();
         var names:Array = [];
         for each(var key:String in QUICK_KEYS)
         {
            names.push(LocalizationData.getName(key));
         }
         var own:int = QuickOrder.keys(this._quickOrder,this._present).indexOf(at);
         var self:PaperDollBase = this;
         this._picker = new QuickKeyPicker(LocalizationData.getName("st_srp_quick_key_pick"),names,own,function(key:int):void
         {
            self.pickQuickKey(at,key);
         });
         var badge:DisplayObject = slot.keyBadge != null ? slot.keyBadge : slot;
         var where:Point = this.globalToLocal(badge.localToGlobal(new Point(0,badge.height + 2)));
         this._picker.x = where.x;
         this._picker.y = where.y;
         addChild(this._picker);
      }

      protected function closePicker() : void
      {
         if(this._picker != null)
         {
            this._picker.close();
            this._picker = null;
         }
      }

      // The place `at` (of _present) takes key `key`: shown at once, sent to srp whole.
      public function pickQuickKey(at:int, key:int) : void
      {
         var order:Array = QuickOrder.picked(this._quickOrder,this._present,at,key);
         if(QuickOrder.code(order) == QuickOrder.code(this._quickOrder))
         {
            return;
         }
         this._quickOrder = order;
         this.labelQuickKeys();
         if(this._quickAsk != null)
         {
            this._quickAsk(QuickOrder.code(order));
         }
      }

      // Each place's key (QuickOrder.keys over the places in the game's order), in its corner.
      protected function labelQuickKeys() : void
      {
         var keys:Array = QuickOrder.keys(this._quickOrder,this._present);
         // by place of _presentSlots: its key's text (none: no key reaches it)
         var texts:Array = [];
         for(var k:int = 0; k < QuickOrder.KEYS; k++)
         {
            if(keys[k] >= 0)
            {
               texts[keys[k]] = LocalizationData.getName(QUICK_KEYS[k]);
            }
         }
         for(var i:int = 0; i < ProfileSlot.QUICK_POSITIONS; i++)
         {
            var slot:IPaperDollSlot = this._slots[ProfileSlot.QUICK_1 + i];
            var at:int = this._presentSlots.indexOf(slot);
            slot.keyLabel = at >= 0 && texts[at] != undefined ? texts[at] : null;
         }
      }

      protected function handleDataChange(event:Event) : void
      {
         invalidate(InvalidationType.DATA);
      }
      
      protected function updateSlotLabels(value:String) : void
      {
         var i:uint = 0;
         var slot:IPaperDollSlot;
         for(; i < _slotNames.length; i++)
         {
            slot = getChildByName(_slotNames[i]) as IPaperDollSlot;
            if(!slot)
            {
               continue;
            }
            slot.label = LocalizationData.getName(this._slotLabels[i]);
         }
         // The quick places' labels and keys (the keys' texts come again when the bindings change).
         invalidateData();
      }
      
      protected function configSlot(slot:IPaperDollSlot) : void
      {
         (slot as DragSlot).dragEnabled = false;
         (slot as ToolTip).tooltipRendererName = "SrvItemHintRednerer";
      }
      
      protected function handleSlotListeners(slot:IPaperDollSlot) : void
      {
         slot.addEventListener(MouseEvent.ROLL_OVER,this.newItemOver);
         slot.addEventListener(MouseEvent.ROLL_OUT,this.newItemOut);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         LocalizationData.addCallback(this.updateSlotLabels,"sell");
         addEventListener(ItemDragSlot.KEY_CLICK,this.onQuickKeyClick);
         var i:uint = 0;
         var slot:IPaperDollSlot;
         for(; i < _slotNames.length; i++)
         {
            slot = getChildByName(_slotNames[i]) as IPaperDollSlot;
            if(!slot)
            {
               continue;
            }
            slot.index = i;
            slot.owner = this;
            slot.selected = false;
            slot.label = LocalizationData.getName(this._slotLabels[i]);
            this._slots[i] = slot;
            this.handleSlotListeners(slot);
            this.configSlot(slot);
         }
      }
      
      protected function sortAmmo() : void
      {
      }
      
      override protected function draw() : void
      {
         var newslots:Array;
         var newitems:IDataProvider;
         var newItemsL:uint;
         var i:uint;
         var slotsL:uint;
         var j:uint;
         var newSlotData:ItemData;
         var slot:IPaperDollSlot;
         var slotData:ItemData;
         var isAmmoSlot:Boolean;
         var shown:ItemData;
         var open:Boolean;
         var pockets:String;
         var rules:String;
         super.draw();
         if(isInvalid(InvalidationType.DATA))
         {
            rules = (this._kitPockets != null ? this._kitPockets : PlayerInfo.pockets()).key;
            newslots = new Array();
            this.sortAmmo();
            newitems = this._dataProvider;
            if(this._dataProvider != null)
            {
               newItemsL = newitems.length;
               i = 0;
               while(i < newItemsL)
               {
                  slotData = newitems[i];
                  if(slotData.additionalSlots)
                  {
                     j = 0;
                     while(j < slotData.additionalSlots.length)
                     {
                        newSlotData = slotData.clone();
                        newSlotData.additionalSlots = null;
                        newSlotData.enabled = false;
                        newSlotData.slotId = slotData.additionalSlots[j];
                        newslots[newSlotData.slotId] = newSlotData;
                        j++;
                     }
                  }
                  i++;
               }
               i = 0;
               while(i < newItemsL)
               {
                  trace("newItemsL",i,newitems[i].name,newitems[i].slotId);
                  newslots[newitems[i].slotId] = newitems[i];
                  i++;
               }
               slotsL = this._slots.length;
               i = 0;
               for(; i < slotsL; i++)
               {
                  slot = this._slots[i] as IPaperDollSlot;
                  trace("DRAW_PDB",i,slot,newslots[i]);
                  if(!slot)
                  {
                     continue;
                  }
                  if(ProfileSlot.isPocket(i) && slot is ItemDragSlot && ItemDragSlot(slot).itemRenderer is ItemRendererQSlot)
                  {
                     ItemRendererQSlot(ItemDragSlot(slot).itemRenderer).pockets = this._kitPockets;
                  }
                  slotData = newslots[i];
                  isAmmoSlot = slotData && slotData.superCategory == SuperCategory.AMMO;
                  shown = slotData && (isAmmoSlot && slotData.value != 0 || !isAmmoSlot) ? slotData : null;
                  open = shown != null ? shown.enabled : true;
                  pockets = ProfileSlot.isPocket(i) ? rules : "";
                  // The cell as it was drawn, and still so (a drop shows its item before the
                  // request, a drag takes it out: the slot's data is then no longer the drawn one).
                  if(i < this._cellItems.length && this._cellItems[i] == shown && slot.data == shown && this._cellOpen[i] == open
                     && this._cellPockets[i] == pockets && !slot.isTemponary())
                  {
                     continue;
                  }
                  this._cellItems[i] = shown;
                  this._cellOpen[i] = open;
                  this._cellPockets[i] = pockets;
                  slot.setData(shown);
                  slot.enabled = open;
                  slot.invalidateData();
                  slot.validateNow();
               }
            }
            slotData = newslots[ProfileSlot.BACK];
            this._tank = slotData != null && MatchEffects.tank(slotData) ? slotData : null;
            this.handleQuickSlots();
            dispatchEvent(new Event(PAPERDOLL_UPDATED));
         }
      }
      
      // A quick slot that holds an item and is no pocket now: the stock lobby sends its item back
      // (LocalPaperDoll does not).
      protected function closeQuickSlot(slot:IPaperDollSlot) : void
      {
         slot.dropSlot();
      }

      protected function handleQuickSlots() : void
      {
         var empty:Array = [];
         this._present = [];
         this._presentSlots = [];
         this.closePicker();
         var i:int;
         var slot:IPaperDollSlot;
         // Each place's label, and which shows the tank: set once below, so a place that is as it
         // was is not drawn again.
         var labels:Array = [];
         var tankAt:int = -1;
         for(i = 0; i < ProfileSlot.QUICK_POSITIONS; i++)
         {
            slot = this._slots[ProfileSlot.QUICK_1 + i];
            slot.artifact = false;
            slot.visible = i < this._slotsN;
            if(slot.enabled != i < this._slotsN)
            {
               slot.enabled = i < this._slotsN;
            }
            labels[i] = LocalizationData.getName("filter_items");
            if(i >= this._slotsN && slot.data != null)
            {
               this.closeQuickSlot(slot);
            }
            if(i < this._slotsN && slot.data != null)
            {
               if(ItemData(slot.data).quickSlotItemSize != QuickSlotSize.WHOLE)
               {
                  this._present.push(QuickOrder.pocket(i));
                  this._presentSlots.push(slot);
               }
            }
            else
            {
               empty.push(i);
            }
         }

         var held:int = ProfileSlot.QUICK_POSITIONS - empty.length;
         var containers:int = ProfileSlot.artifactCount(held,this._slotsA);
         var tank:Boolean = this._tank != null && empty.length > containers;
         var extras:int = containers + (tank ? 1 : 0);
         this._shownPlaces = Math.min(ProfileSlot.QUICK_POSITIONS,this._slotsN + extras);
         this._firstContainer = -1;
         // Use the last free physical positions in the visible row. Occupied pockets
         // stay where the player equipped them, even with holes between them.
         var free:int = this._shownPlaces - held - extras;
         for(var n:int = 0; n < extras; n++)
         {
            i = empty[free + n];
            slot = this._slots[ProfileSlot.QUICK_1 + i];
            slot.visible = true;
            if(tank && n == 0)
            {
               tankAt = i;
               labels[i] = "";
               this._present.push(QuickOrder.TANK);
            }
            else
            {
               if(this._firstContainer < 0)
               {
                  this._firstContainer = i;
               }
               labels[i] = LocalizationData.getName("pd_artifact");
               slot.artifact = true;
               this._present.push(QuickOrder.container(n - (tank ? 1 : 0)));
            }
            this._presentSlots.push(slot);
         }
         for(i = 0; i < ProfileSlot.QUICK_POSITIONS; i++)
         {
            slot = this._slots[ProfileSlot.QUICK_1 + i];
            slot.quickPreview = i == tankAt ? this._tank : null;
            slot.label = labels[i];
         }
         this.labelQuickKeys();
      }
      
      protected function newItemOut(e:MouseEvent) : void
      {
         if(!e || !e.target)
         {
            return;
         }
         var btn:* = e.target;
         dispatchEvent(new ListEvent(ListEvent.ITEM_ROLL_OUT,true,false,e.target.index,-1,-1,e.target as IListItemRenderer,e.target.data));
      }
      
      protected function newItemOver(e:MouseEvent) : void
      {
         if(!e || !e.target)
         {
            return;
         }
         var btn:* = e.target;
         dispatchEvent(new ListEvent(ListEvent.ITEM_ROLL_OVER,true,false,e.target.index,-1,-1,e.target as IListItemRenderer,e.target.data));
      }
   }
}

