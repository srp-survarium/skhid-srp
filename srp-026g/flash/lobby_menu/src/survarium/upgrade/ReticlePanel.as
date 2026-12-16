package survarium.upgrade
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Point;
   import flash.text.TextField;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.controls.TileListSmoothR;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.gfx.MouseEventEx;
   import survarium.constants.ItemPlace;
   import survarium.controls.InventoryList;
   import survarium.controls.Modals;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.player.LocalPlayerProfile;

   // The Modification column and the inventory grid form one page. Borrowing the list
   // leaves the underlying weapon, its filters and its selected item intact.
   public class ReticlePanel extends Sprite
   {
      private static const WIDTH:int = 336;
      private static const INSET:int = 18;
      private static const INNER:int = WIDTH - 2 * INSET;
      private static const ROW:int = 105;
      private static const KEYS:Array = ["st_srp_reticle_key_pattern","st_srp_reticle_key_size","st_srp_reticle_key_colour","st_srp_reticle_key_brightness"];

      public var dialog:Sprite = new Sprite();
      public var shortcuts:Array = [];
      public var buyButton:SightButton = new SightButton(INNER,46);
      public var itemName:TextField;
      public var closeButton:CloseButtonDef = new CloseButtonDef();
      public var hint:TextField;
      public var labels:Array = [];
      public var values:Array = [];
      public var options:Array = [];
      public var slots:Array = [];
      public var slider:Sprite = new Sprite();
      private var rows:Sprite = new Sprite();
      private var shield:Sprite = new Sprite();
      private var obscured:Array = [];
      private var _current:ItemData;
      private var inventory:InventoryList;
      private var window:UpgradeWindow;
      private var previous:DataProvider;
      private var selected:ItemData;
      private var scroll:Number;
      private var choice:ReticleChoice;
      private var dragStart:ReticleChoice;
      private var fitted:Array;

      public function ReticlePanel()
      {
         super();
         name = "reticleEditor";
         addChild(shield);
         addChild(dialog);
         dialog.addChild(rows);
         itemName = SightButton.field(dialog,"itemName",INSET,12,WIDTH - 70);
         buyButton.x = INSET;
         buyButton.addEventListener(ButtonEvent.CLICK,onBuy);
         dialog.addChild(buyButton);
         closeButton.setActualSize(36,36);
         closeButton.x = WIDTH - 46;
         closeButton.y = 10;
         closeButton.addEventListener(ButtonEvent.CLICK,close);
         dialog.addChild(closeButton);
         hint = SightButton.field(this,"previewHint",0,0,660);
         for(var i:int = 0; i < 2; i++)
         {
            var slot:SightButton = new SightButton(148,56);
            slot.x = INSET + i * 152;
            slot.y = 64;
            slot.addEventListener(ButtonEvent.CLICK,onSlot);
            slot.caption.x = 48;
            slot.caption.width = 96;
            slots.push(slot);
            dialog.addChild(slot);
         }
         for each(var field:int in ReticleChoice.STEPPERS)
         {
            var y0:int = field * ROW;
            labels[field] = SightButton.field(rows,"label" + field,INSET,y0,124);
            values[field] = SightButton.field(rows,"value" + field,INSET + 128,y0,INNER - 128);
            options[field] = [];
            var shortcut:TextField = SightButton.field(rows,"key" + field,INSET,y0 + 79,INNER);
            shortcuts[field] = shortcut;
            SightButton.fit(shortcut,"",0x91A7B2,16,"right");
            LocalizationData.addTextField(shortcut,KEYS[field]);
         }
         slider.x = INSET;
         slider.y = ReticleChoice.BRIGHTNESS * ROW + 33;
         slider.buttonMode = true;
         slider.addEventListener(MouseEvent.MOUSE_DOWN,onBrightness);
         rows.addChild(slider);
      }

      public function get current() : ItemData
      {
         return _current;
      }

      public function open(list:InventoryList, item:ItemData) : void
      {
         inventory = list;
         window = inventory.parent["modifierWindow"] as UpgradeWindow;
         var grid:TileListSmoothR = inventory.itemsTileList;
         previous = grid.dataProvider as DataProvider;
         selected = previous && grid.selectedIndex >= 0 ? previous[grid.selectedIndex] as ItemData : null;
         scroll = grid.scrollPosition;
         for each(var key:String in ["player_profile","item_control","dragRegion"])
         {
            if(key in inventory.parent) obscure(inventory.parent[key] as DisplayObject);
         }
         if(window) window.alpha = window.infoContainer.alpha = 0;
         inventory.parent.addChild(this);
         // Presses select copies here. They cannot equip, remove or drag them.
         grid.addEventListener(MouseEvent.MOUSE_DOWN,pick,true,100);
         grid.addEventListener(MouseEvent.CLICK,pick,true,100);
         grid.addEventListener(MouseEvent.DOUBLE_CLICK,pick,true,100);
         stage.addEventListener(Event.RESIZE,layout,false,-1);
         doubleClickEnabled = true;
         addEventListener(MouseEvent.DOUBLE_CLICK,onReset);
         choose(item);
         Modals.open(this,Modals.LOBBY,close,shown);
      }

      private function shown() : Boolean
      {
         return stage != null && visible;
      }

      public function choose(item:ItemData) : void
      {
         if(item === _current || !item) return;
         var offer:ReticleChoice = inventory.reticleOffer(item);
         if(!item.reticle && !offer) return;
         endBrightness();
         _current = item;
         if(offer) preview(offer);
         else ExternalInterface.call("srp_inspect_reticle",item.itemId);
         refresh();
      }

      private function pick(e:MouseEvent) : void
      {
         var target:DisplayObject = e.target as DisplayObject;
         while(target && target != inventory.itemsTileList)
         {
            if(target is IListItemRenderer)
            {
               e.stopImmediatePropagation();
               var mouse:MouseEventEx = e as MouseEventEx;
               if(e.type != MouseEvent.CLICK) return;
               if(mouse && mouse.buttonIdx == MouseEventEx.RIGHT_BUTTON)
               {
                  inventory.showContextMenu(target as DragSlot);
               }
               else if(!mouse || mouse.buttonIdx == MouseEventEx.LEFT_BUTTON)
               {
                  inventory.editReticle(Object(target).data as ItemData);
               }
               return;
            }
            target = target.parent;
         }
      }

      private function onSlot(e:ButtonEvent) : void
      {
         inventory.editReticle(fitted[slots.indexOf(e.currentTarget)] as ItemData);
      }

      private function layout(event:Event = null) : void
      {
         var w:Number = MainScene.stageWidth;
         var h:Number = MainScene.stageHeight;
         var top:Number = UpgradeWindow.columnTop(inventory);
         var right:Number = UpgradeWindow.columnRight(inventory);
         buyButton.y = rows.y + slider.y + ROW - 31;
         var height:int = buyButton.y + (buyButton.visible ? 58 : 10);
         dialog.graphics.clear();
         plate(0,0,WIDTH,height,0x03070A);
         plate(2,2,WIDTH - 4,height - 4,0x374850);
         plate(3,3,WIDTH - 6,height - 6,0x0F181E);
         plate(3,3,WIDTH - 6,50,0x090F14);
         plate(3,53,WIDTH - 6,1,0xB28D56);
         dialog.scaleX = dialog.scaleY = Math.min(1,(h - top - 60) / height);
         dialog.x = Math.round(right - WIDTH * dialog.scaleX);
         dialog.y = top;
         hint.width = Math.min(660,dialog.x - 42);
         hint.x = Math.round((dialog.x - hint.width) / 2);
         hint.y = h - 112;
         SightButton.fit(hint,LocalizationData.getName("st_srp_reticle_preview_hint"),0xDFE8ED,20);
         graphics.clear();
         graphics.beginFill(0x04090D,0.01);
         graphics.drawRect(0,0,dialog.x,h);
         graphics.endFill();
         graphics.beginFill(0x04090D,0.78);
         graphics.drawRect(hint.x - 8,hint.y - 7,hint.width + 16,44);
         graphics.endFill();
         // Block controls outside the column and the live tile grid.
         shield.graphics.clear();
         var grid:TileListSmoothR = inventory.itemsTileList;
         var p:Point = globalToLocal(grid.localToGlobal(new Point()));
         shield.graphics.beginFill(0,0.01);
         shield.graphics.drawRect(0,0,w,100);
         shield.graphics.drawRect(0,h - 60,w,60);
         shield.graphics.drawRect(0,100,92,h - 160);
         shield.graphics.drawRect(inventory.x + 580,100,w - inventory.x - 580,h - 160);
         shield.graphics.endFill();
         shield.graphics.beginFill(0x04090D,0.42);
         shield.graphics.drawRect(inventory.x,inventory.y,580,p.y - inventory.y);
         shield.graphics.drawRect(inventory.x,p.y + grid.height,580,Math.max(0,h - 60 - p.y - grid.height));
         shield.graphics.endFill();
      }

      private function plate(x:int, y:int, w:int, h:int, colour:uint) : void
      {
         dialog.graphics.beginFill(colour);
         dialog.graphics.drawRect(x,y,w,h);
         dialog.graphics.endFill();
      }

      private function obscure(layer:DisplayObject) : void
      {
         if(layer)
         {
            obscured.push({layer:layer,visible:layer.visible});
            layer.visible = false;
         }
      }

      private function onReset(e:MouseEvent) : void
      {
         if(e.target == this) ExternalInterface.call("srp_inspect_reset");
      }

      public function close(event:Event = null) : void
      {
         if(!_current) return;
         endBrightness();
         ExternalInterface.call("srp_end_inspection");
         var grid:TileListSmoothR = inventory.itemsTileList;
         grid.removeEventListener(MouseEvent.MOUSE_DOWN,pick,true);
         grid.removeEventListener(MouseEvent.CLICK,pick,true);
         grid.removeEventListener(MouseEvent.DOUBLE_CLICK,pick,true);
         _current = null;
         inventory.resumeInventory();
         grid.selectedIndex = selected && grid.dataProvider ? (grid.dataProvider as Array).indexOf(selected) : -1;
         grid.validateNow();
         grid.scrollPosition = scroll;
         previous = null;
         selected = null;
         for each(var entry:Object in obscured)
         {
            entry.layer.visible = entry.visible;
         }
         obscured.length = 0;
         if(window)
         {
            window.alpha = 1;
            window.infoContainer.alpha = 1;
         }
         Modals.leave(this);
         if(stage)
         {
            stage.removeEventListener(Event.RESIZE,layout);
            removeEventListener(MouseEvent.DOUBLE_CLICK,onReset);
            if(stage.focus && contains(stage.focus)) stage.focus = null;
         }
         if(parent) parent.removeChild(this);
         inventory = null;
         fitted = null;
         window = null;
      }

      public function refresh() : void
      {
         var grid:TileListSmoothR = inventory.itemsTileList;
         var items:DataProvider = inventory.reticleItems();
         var same:Boolean = grid.dataProvider != previous && items.length == grid.dataProvider.length;
         for(var i:int = 0; same && i < items.length; i++) same = items[i] === grid.dataProvider[i];
         if(!same) grid.dataProvider = items;
         else grid.dataProvider.invalidate();
         grid.selectedIndex = (items as Array).indexOf(_current);
         grid.validateNow();
         fitted = window ? window.reticleSlots : [];
         // A single tab cannot switch anything. The grid already lists every copy.
         var hasSlots:Boolean = fitted.length == 2 && fitted[0] && fitted[0].reticle && fitted[1] && fitted[1].reticle;
         for(i = 0; i < slots.length; i++)
         {
            var slot:SightButton = slots[i];
            var item:ItemData = fitted[i] as ItemData;
            slot.visible = hasSlots;
            if(!slot.visible) continue;
            slot.text = LocalizationData.getName(i == 0 ? "st_srp_scope_slot" : "st_srp_second_sight");
            slot.chosen = item === _current;
            ReticlePreview.badge(slot,item.reticle,26,28,40);
         }
         rows.y = hasSlots ? 134 : 70;
         buyButton.visible = _current.descriptor == ItemPlace.SHOP;
         if(buyButton.visible) buyButton.text = LocalizationData.getName("buy") + "   " + _current.cost;
         SightButton.fit(itemName,_current.name,0xF5D6A0,24,"left");
         // A reply to a previous change can arrive during a drag or preview.
         var live:ReticleChoice = buyButton.visible ? choice : _current.reticle;
         show(dragStart ? live.choosing(ReticleChoice.BRIGHTNESS,choice.value(ReticleChoice.BRIGHTNESS)) : live);
         layout();
      }

      private function show(value:ReticleChoice) : void
      {
         choice = value;
         var extra:int = choice.count(ReticleChoice.PATTERN) > 8 ? 50 : 0;
         slider.y = ReticleChoice.BRIGHTNESS * ROW + extra + 33;
         for each(var field:int in ReticleChoice.STEPPERS)
         {
            labels[field].y = values[field].y = field * ROW + (field == ReticleChoice.PATTERN ? 0 : extra);
            shortcuts[field].y = field * ROW + extra + 79;
            SightButton.fit(labels[field],LocalizationData.getName(ReticleChoice.labelKey(field)),0xB4C0C7,21,"left");
            SightButton.fit(values[field],choice.text(field),0xEFF3F2,22,"right");
            if(field == ReticleChoice.BRIGHTNESS) drawBrightness();
            else drawOptions(field);
         }
      }

      private function drawOptions(field:int) : void
      {
         var buttons:Array = options[field];
         var n:int = choice.count(field);
         var columns:int = n > 8 ? Math.ceil(n / 2) : n;
         var width:int = Math.floor((INNER + 4) / columns) - 4;
         var height:int = 46;
         if(buttons.length != n)
         {
            while(buttons.length) rows.removeChild(buttons.pop());
            for(var i:int = 0; i < n; i++)
            {
               var b:SightButton = new SightButton(width,height);
               b.x = INSET + (i % columns) * (width + 4);
               b.addEventListener(ButtonEvent.CLICK,onOption);
               rows.addChild(b);
               buttons.push(b);
               var icon:Sprite = field == ReticleChoice.PATTERN ? new ReticlePreview(false) : new Sprite();
               icon.mouseEnabled = icon.mouseChildren = false;
               icon.name = "symbol";
               icon.x = int(width / 2);
               icon.y = int(height / 2) - 1;
               b.addChild(icon);
            }
         }
         for(i = 0; i < n; i++)
         {
            b = buttons[i];
            b.y = labels[field].y + 31 + int(i / columns) * (height + 4);
            b.chosen = choice.value(field) == i;
            icon = b.getChildByName("symbol") as Sprite;
            var option:ReticleChoice = choice.choosing(field,i);
            icon.graphics.clear();
            if(field == ReticleChoice.PATTERN)
            {
               icon.scaleX = icon.scaleY = Math.min(width - 6,height - 8) / 98;
               ReticlePreview(icon).show(option.choosing(ReticleChoice.SIZE,0),true);
            }
            else if(field == ReticleChoice.SIZE)
            {
               icon.graphics.beginFill(b.chosen ? 0xF5D6A0 : 0xBDCDD5);
               icon.graphics.drawCircle(0,0,10 - 6 * i / Math.max(1,n - 1));
               icon.graphics.endFill();
            }
            else
            {
               icon.graphics.beginFill(ReticlePreview.swatch(option));
               icon.graphics.drawRect(-Math.min(18,width / 3),-6,Math.min(36,2 * width / 3),12);
               icon.graphics.endFill();
            }
         }
      }

      private function onOption(e:ButtonEvent) : void
      {
         for(var field:int = 0; field < ReticleChoice.BRIGHTNESS; field++)
         {
            var index:int = options[field].indexOf(e.currentTarget);
            if(index >= 0) apply(field,index);
         }
      }

      private function drawBrightness() : void
      {
         var x0:int = 9 + Math.round((INNER - 18) * choice.value(ReticleChoice.BRIGHTNESS) / 10);
         slider.graphics.clear();
         slider.graphics.beginFill(0x10191F);
         slider.graphics.drawRect(0,0,INNER,44);
         slider.graphics.endFill();
         slider.graphics.beginFill(0x45535A);
         slider.graphics.drawRect(9,19,INNER - 18,6);
         for(var i:int = 0; i <= 10; i++) slider.graphics.drawRect(8 + Math.round((INNER - 18) * i / 10),31,2,5);
         slider.graphics.endFill();
         slider.graphics.beginFill(0xD6A35D);
         slider.graphics.drawRect(9,19,x0 - 9,6);
         slider.graphics.endFill();
         slider.graphics.beginFill(0xF1DBAA);
         slider.graphics.drawRect(x0 - 7,7,14,30);
         slider.graphics.endFill();
      }

      private function onBrightness(e:MouseEvent) : void
      {
         if(dragStart) return;
         dragStart = choice;
         stage.addEventListener(MouseEvent.MOUSE_MOVE,moveBrightness);
         stage.addEventListener(MouseEvent.MOUSE_UP,endBrightness,true);
         stage.addEventListener(MouseEvent.MOUSE_UP,endBrightness);
         stage.addEventListener(Event.DEACTIVATE,endBrightness);
         stage.addEventListener(Event.MOUSE_LEAVE,endBrightness);
         moveBrightness(e);
      }

      private function moveBrightness(e:MouseEvent) : void
      {
         var local:Point = slider.globalToLocal(new Point(e.stageX,e.stageY));
         var index:int = Math.max(0,Math.min(10,Math.round((local.x - 9) * 10 / (INNER - 18))));
         if(index == choice.value(ReticleChoice.BRIGHTNESS)) return;
         choice = choice.choosing(ReticleChoice.BRIGHTNESS,index);
         values[ReticleChoice.BRIGHTNESS].text = choice.text(ReticleChoice.BRIGHTNESS);
         drawBrightness();
         // Only the renderer needs intermediate values. Saving here rebuilds the inventory.
         if(_current.descriptor == ItemPlace.SHOP) preview(choice);
         else ExternalInterface.call("srp_inspect_brightness",_current.itemId,index);
      }

      private function endBrightness(event:Event = null) : void
      {
         if(!dragStart) return;
         var start:ReticleChoice = dragStart;
         dragStart = null;
         if(stage)
         {
            stage.removeEventListener(MouseEvent.MOUSE_MOVE,moveBrightness);
            stage.removeEventListener(MouseEvent.MOUSE_UP,endBrightness,true);
            stage.removeEventListener(MouseEvent.MOUSE_UP,endBrightness);
            stage.removeEventListener(Event.MOUSE_LEAVE,endBrightness);
            stage.removeEventListener(Event.DEACTIVATE,endBrightness);
         }
         if(start === choice || !_current || !_current.reticle) return;
         if(start.value(ReticleChoice.BRIGHTNESS) != choice.value(ReticleChoice.BRIGHTNESS)) save(choice);
         else ExternalInterface.call("srp_inspect_brightness",_current.itemId);
      }

      private function apply(field:int, index:int) : void
      {
         if(!_current) return;
         var next:ReticleChoice = choice.choosing(field,index);
         if(next === choice) return;
         show(next);
         save(next);
      }

      private function save(next:ReticleChoice) : void
      {
         if(_current.descriptor == ItemPlace.SHOP) preview(next);
         else send(_current.itemId,next);
      }

      private function preview(next:ReticleChoice) : void
      {
         choice = next;
         ExternalInterface.call("srp_inspect_offer",_current.dictId,next.value(0),next.value(1),next.value(2),next.value(3));
      }

      private static function send(id:uint, next:ReticleChoice) : void
      {
         LocalPlayerProfile.itemCall("srp_set_reticle",id,next.value(0),next.value(1),next.value(2),next.value(3));
      }

      private function onBuy(e:ButtonEvent) : void
      {
         buy(_current);
      }

      public function buy(item:ItemData) : void
      {
         if(!inventory || !inventory.reticleOffer(item)) return;
         choose(item);
         endBrightness();
         var chosen:ReticleChoice = choice;
         inventory.buyForWindow(item,function(ids:Array):void
         {
            // The normal purchase queue resolves a guessed ID only after success
            // and drops this call if the server refuses the purchase.
            if(ids && ids.length) send(uint(ids[0]),chosen);
         });
      }
   }
}
