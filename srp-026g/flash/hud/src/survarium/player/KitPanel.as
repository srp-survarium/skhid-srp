package survarium.player
{
   import flash.display.Bitmap;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import survarium.constants.ItemCategory;
   import survarium.data.IconContainer;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.interfaces.IItemFactory;
   
   // The kit under the mouse on the kit screen (docs/notes/kit-panel.md): every slot of it with its
   // item's icon, an empty one with its name: the weapons, the ammunition, the clothes, then the quick
   // positions (the pockets, then the artefact containers).
   //
   // The kit's items are the game's (setup_player_profiles, each {dictId, slotId, condition_or_stack}).
   // How many pockets and containers it has and the artefacts in them are the match's: the panel asks the
   // exe (srp_kit_preview(kit), patch 530), answered root.srp_kit_preview -> preview. An artefact Courier
   // would bring at a spawn in this kit has a yellow frame and the skill's name.
   public class KitPanel extends Sprite
   {
      
      public static const WIDTH:Number = 632;
      
      public static const HEIGHT:Number = 252;
      
      // The slots of a kit (the lobby's ProfileSlot), as the rows show them.
      private static const WEAPONS:Array = [7,10];
      
      private static const AMMUNITION:Array = [8,9,11,12,19,20,21,22];
      
      private static const CLOTHES:Array = [0,1,2,3,5,4,6];
      
      private static const CLOTHES_NAMES:Array = ["pd_head","pd_mask","pd_torso","pd_back","pd_hands","pd_legs","pd_foot"];
      
      private static const FIRST_POCKET:int = 13;
      
      // Pockets and containers together.
      private static const POSITIONS:int = 6;
      
      private static const PAD:Number = 10;
      
      private static const GAP:Number = 4;
      
      private static const INNER:Number = WIDTH - 2 * PAD;
      
      private static const WEAPON_HEIGHT:Number = 76;
      
      private static const ROW:Number = 48;
      
      // A weapon's icon on the panel; every other icon is its sheet's size.
      private static const WEAPON_ICON:Number = 150;
      
      private static const TEXT:uint = 0xD8D8D8;
      
      private static const DIM:uint = 0x7C7C7C;
      
      private static const COURIER:uint = 0xF2C230;
      
      // the exe's calls (ExternalInterface.call; a harness puts its own)
      public var call:Function = ExternalInterface.call;
      
      private var _items:IItemFactory;
      
      private var _format:TextFormat;
      
      // the kit shown and its number, while shown
      private var _kit:Object;
      
      private var _index:int = -1;
      
      private var _pockets:int;
      
      private var _containers:int;
      
      // the containers' artefacts' dictionary ids, the kit's own first
      private var _artefacts:Array;
      
      private var _own:int;
      
      public function KitPanel(items:IItemFactory)
      {
         super();
         this._items = items;
         new IconContainer("weapons",128,62,new KitWeaponIcons(),true,0,0,0,false);
         new IconContainer("equipment",86,42,new KitEquipmentIcons(),true,0,0,0,false);
         new IconContainer("consumables",86,42,new KitItemIcons(),true,0,0,0,false);
         // DefaultLabel3 copies its <b> text to the default format on frame 1. This
         // offstage label may never run that script. Only the bold face is embedded.
         var source:TextField = new DefaultLabel3().textField;
         this._format = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
         this._format.bold = true;
         this._format.italic = false;
         this._format.letterSpacing = 0;
         mouseEnabled = false;
         mouseChildren = false;
         visible = false;
      }
      
      public function show(index:int, kit:Object) : void
      {
         this._index = index;
         this._kit = kit;
         this._pockets = kit.item_slots;
         this._containers = kit.artifact_slots;
         this._artefacts = [];
         this._own = 0;
         visible = true;
         this.draw();
         this.call("srp_kit_preview",String(index));
      }
      
      public function hide() : void
      {
         visible = false;
         this._index = -1;
         this._kit = null;
      }
      
      // The exe's answer: the first `own` artefacts are in the kit, the others come by Courier.
      public function preview(index:int, pockets:int, containers:int, own:int, artefacts:Array) : void
      {
         if(index != this._index)
         {
            return;
         }
         this._pockets = pockets;
         this._containers = containers;
         this._own = own;
         this._artefacts = artefacts.filter(function(id:uint, i:int, all:Array):Boolean
         {
            return id != 0;
         });
         this.draw();
      }
      
      private function draw() : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         graphics.clear();
         graphics.lineStyle(1,0x5E5E5E,0.8,true);
         graphics.beginFill(0x0C0C0E,0.88);
         graphics.drawRect(0,0,WIDTH,HEIGHT);
         graphics.endFill();
         var bySlot:Object = this.itemsBySlot();
         var y:Number = PAD;
         var width:Number = (INNER - GAP) / 2;
         for(var i:int = 0; i < WEAPONS.length; i++)
         {
            this.drawWeapon(bySlot[WEAPONS[i]],PAD + i * (width + GAP),y,width);
         }
         y += WEAPON_HEIGHT + GAP;
         width = columnWidth(AMMUNITION.length);
         for(i = 0; i < AMMUNITION.length; i++)
         {
            this.drawSlot(bySlot[AMMUNITION[i]],null,PAD + i * (width + GAP),y,width);
         }
         y += ROW + GAP;
         width = columnWidth(CLOTHES.length);
         for(i = 0; i < CLOTHES.length; i++)
         {
            this.drawSlot(bySlot[CLOTHES[i]],CLOTHES_NAMES[i],PAD + i * (width + GAP),y,width);
         }
         this.drawQuick(bySlot,y + ROW + GAP);
      }
      
      private static function columnWidth(columns:int) : Number
      {
         return (INNER - (columns - 1) * GAP) / columns;
      }
      
      // The kit's items by slot. A piece that takes other slots too (an exoskeleton's body: the back and
      // the legs) is there as well, `enabled` false.
      private function itemsBySlot() : Object
      {
         var bySlot:Object = {};
         var worn:Array = [];
         var item:ItemData;
         for each(var given:Object in this._kit.items)
         {
            item = this._items.createItemData(given);
            item.enabled = true;
            worn.push(item);
            for each(var covered:int in item.additionalSlots)
            {
               var part:ItemData = item.clone();
               part.enabled = false;
               bySlot[covered] = part;
            }
         }
         for(var i:int = 0; i < worn.length; i++)
         {
            if(!worn[i].isStack || worn[i].value > 0)
            {
               bySlot[this._kit.items[i].slotId] = worn[i];
            }
         }
         return bySlot;
      }
      
      // The pockets' items, the empty pockets, then the containers: the order the match lays them in.
      private function drawQuick(bySlot:Object, y:Number) : void
      {
         var width:Number = columnWidth(POSITIONS);
         var at:int = 0;
         for(var slot:int = FIRST_POCKET; slot < FIRST_POCKET + POSITIONS; slot++)
         {
            if(bySlot[slot])
            {
               this.drawSlot(bySlot[slot],"filter_items",PAD + at++ * (width + GAP),y,width);
            }
         }
         var containers:int = Math.min(this._containers,POSITIONS - at);
         for(var pockets:int = Math.min(this._pockets,POSITIONS - containers); at < pockets; at++)
         {
            this.drawSlot(null,"filter_items",PAD + at * (width + GAP),y,width);
         }
         for(var i:int = 0; i < containers; i++)
         {
            var artefact:ItemData = null;
            if(i < this._artefacts.length)
            {
               artefact = this._items.createItemData({dictId:this._artefacts[i]});
               artefact.enabled = true;
            }
            this.drawSlot(artefact,"pd_artifact",PAD + at++ * (width + GAP),y,width,artefact && i >= this._own);
         }
      }
      
      private function drawWeapon(item:ItemData, x:Number, y:Number, width:Number) : void
      {
         this.drawFrame(x,y,width,WEAPON_HEIGHT,item != null,false);
         if(!item)
         {
            this.addText(LocalizationData.getName("pd_weapon"),x,y,width,WEAPON_HEIGHT,14,DIM);
            return;
         }
         this.addIcon(item,x + 4,y,WEAPON_ICON,WEAPON_HEIGHT,WEAPON_ICON);
         this.addText(item.name,x + WEAPON_ICON + 8,y,width - WEAPON_ICON - 12,WEAPON_HEIGHT,15,TEXT);
      }
      
      private function drawSlot(item:ItemData, name:String, x:Number, y:Number, width:Number, courier:Boolean = false) : void
      {
         this.drawFrame(x,y,width,ROW,item != null,courier);
         if(!item)
         {
            if(name)
            {
               this.addText(LocalizationData.getName(name),x,y,width,ROW,12,DIM);
            }
            return;
         }
         this.addIcon(item,x,y,width,courier ? ROW - 10 : ROW);
         if(item.isStack && item.category != ItemCategory.ARTEFACTS)
         {
            this.addText("x" + item.value,x,y + ROW - 20,width - 2,20,13,TEXT,TextFormatAlign.RIGHT);
         }
         if(courier)
         {
            this.addText(LocalizationData.getName("st_srp_hud_courier"),x,y + ROW - 16.5,width,17,11,COURIER);
         }
      }
      
      private function drawFrame(x:Number, y:Number, width:Number, height:Number, filled:Boolean, courier:Boolean) : void
      {
         // Scaleform strokes the path from the graphics origin to an offset
         // rectangle. Give each border its own origin at the slot's corner.
         var frame:Shape = new Shape();
         frame.x = x;
         frame.y = y;
         frame.graphics.lineStyle(courier ? 2 : 1,courier ? COURIER : filled ? 0x6A6A6A : 0x333333,1,true);
         frame.graphics.beginFill(filled ? 0x26282A : 0x000000,filled ? 0.7 : 0.35);
         frame.graphics.drawRect(0,0,width,height);
         frame.graphics.endFill();
         addChildAt(frame,0);
      }
      
      // The item's icon in the middle of a box; one that only covers the slot, dimmed.
      private function addIcon(item:ItemData, x:Number, y:Number, width:Number, height:Number, size:Number = NaN) : void
      {
         var icon:Bitmap = item.icon.bitmap;
         if(!isNaN(size))
         {
            icon.scaleX = icon.scaleY = size / icon.width;
         }
         icon.x = x + (width - icon.width) / 2;
         icon.y = y + (height - icon.height) / 2;
         icon.alpha = item.enabled ? 1 : 0.35;
         addChild(icon);
      }
      
      // A text in the middle of a box, on as many lines as fit, smaller until it does.
      private function addText(text:String, x:Number, y:Number, width:Number, height:Number, size:int, colour:uint, align:String = "center") : void
      {
         var field:TextField = new TextField();
         field.embedFonts = true;
         field.selectable = false;
         field.multiline = true;
         field.wordWrap = true;
         field.width = width;
         do
         {
            this._format.size = size;
            this._format.color = colour;
            this._format.align = align;
            field.defaultTextFormat = this._format;
            field.text = text;
            // the same text given again keeps the size it had
            field.setTextFormat(this._format);
         }
         while((field.textHeight > height - 2 || isBroken(field)) && --size > 7);
         field.height = field.textHeight + 5;
         field.x = x;
         field.y = y + (height - field.height) / 2;
         addChild(field);
      }
      
      // Whether a line ends inside a word: the box is narrower than the word.
      private static function isBroken(field:TextField) : Boolean
      {
         for(var line:int = 1; line < field.numLines; line++)
         {
            var end:String = field.text.charAt(field.getLineOffset(line) - 1);
            if(end != " " && end != "-")
            {
               return true;
            }
         }
         return false;
      }
   }
}
