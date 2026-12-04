package survarium.messages
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.geom.Rectangle;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.utils.getDefinitionByName;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ToolTip;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.gfx.TextFieldEx;
   import survarium.Util;
   import survarium.buttons.CheckBoxValue;
   import survarium.buttons.ModificatorListRenderer;
   import survarium.controls.ButtonBarDynam;
   import survarium.controls.FixedText;
   import survarium.controls.IconRenderer;
   import survarium.controls.ItemRendererBase;
   import survarium.controls.Message;
   import survarium.controls.PlayerInfo;
   import survarium.controls.SilverPrice;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.item.ModificationRolls;
   import survarium.item.ItemFactory;
   import survarium.item.RerollPreview;
   import survarium.player.LocalPlayerProfile;
   import survarium.item.PossibleModifiers;
   import survarium.constants.MoneyType;
   import survarium.constants.RerollChoice;

   public class MessageRerollItem extends MessageAccept
   {

      // The item's picture hovered and left: the lobby shows cardItem's card, the inventory's
      // (LobbyMenu.showRerollItemHint), and takes it away.
      public static const SHOW_CARD:String = "rerollShowCard";

      public static const HIDE_CARD:String = "rerollHideCard";

      // The original movie places the game's lock hint (one modification an item) on this window;
      // since any modification may be changed it is not used (configUI hides it).
      public var lockedHint:ToolTip;
      
      public var buttonReroll:Button;
      
      public var buttonCraft:Button;
      
      public var sellerIcon:MovieClip;
      
      public var background:MovieClip;
      
      public var lockBackground:MovieClip;
      
      public var rankIcon:MovieClip;
      
      public var corners:MovieClip;
      
      public var buttonsBack:MovieClip;
      
      public var rerollContainer:MovieClip;
      
      public var wheels:MovieClip;
      
      public var checkBoxRegularCost:CheckBoxValue;
      
      public var checkBoxPremiumCost:CheckBoxValue;

      // The price, in place of the silver checkbox (SilverPrice): made with the window's data.
      private var _price:SilverPrice;
      
      public var iconSlot:IconRenderer;
      
      public var labelText:TextField;
      
      public var labelItemName:TextField;
      
      public var itemName:FixedText;
      
      public var labelChooseModifier:TextField;
      
      public var labelChooseModifier2:TextField;
      
      public var decriptionLabel:TextField;
      
      public var decriptionTimerLabel:TextField;
      
      public var modifiersList:ButtonBarDynam;
      
      public var modifiersList2:ButtonBarDynam;
      
      public var itemRenderer:ItemRendererBase;
      
      
      protected var _rerollCost:int = 0;
      
      protected var _itemId:uint = 0;
      
      protected var _modifierSelection:*;

      private var _preview:Array;
      private var _ready:Boolean;
      public function MessageRerollItem()
      {
         trace("MessageRerollItem",this.modifiersList,this.modifiersList2,this.checkBoxRegularCost,this.checkBoxPremiumCost,this.wheels,this.rerollContainer,this.buttonReroll,this.buttonCraft);
         super();
      }
      
      override protected function cleanUp(event:Event = null) : void
      {
         this._preview = null;
         // closed under the pointer (Enter, Esc): its card goes with it
         dispatchEvent(new Event(HIDE_CARD,true));
         if(this._possible)
         {
            this._possible.dispose();
         }
         this.itemRenderer.data = null;
         super.cleanUp();
      }

      // The item the window shows, null before it is filled.
      public function get cardItem() : Object
      {
         return this.itemRenderer.data;
      }

      private function onItemOver(e:MouseEvent) : void
      {
         if(this.itemRenderer.data != null)
         {
            dispatchEvent(new Event(SHOW_CARD,true));
         }
      }

      private function onItemOut(e:MouseEvent) : void
      {
         dispatchEvent(new Event(HIDE_CARD,true));
      }

      override protected function configUI() : void
      {
         var rendererClass:Class = getDefinitionByName("SrvItemRendererFull") as Class;
         var modifiers:Array;
         var modifierCount:uint;
         var options:Array;
         var iconContainer:IconContainer;
         var i:uint;
         var modifier:Object;
         itemRenderer = new rendererClass();
         this.itemRenderer.x = 10;
         this.itemRenderer.y = 42;
         // Hovering the item's picture shows its card, the inventory's, its modifications applied
         // (the owner, 2026-10-23; at the inventory's size, 2026-11-06). The picture's own back is
         // a fill of alpha 0, which takes no hover: a 0.01 one over it.
         this.itemRenderer.addEventListener(MouseEvent.ROLL_OVER,this.onItemOver);
         this.itemRenderer.addEventListener(MouseEvent.ROLL_OUT,this.onItemOut);
         this.itemRenderer.graphics.beginFill(0,0.01);
         this.itemRenderer.graphics.drawRect(this.itemRenderer.iconRenderer.x,this.itemRenderer.iconRenderer.y,this.itemRenderer.iconRenderer.width,this.itemRenderer.iconRenderer.height);
         this.itemRenderer.graphics.endFill();
         addChildAt(this.itemRenderer,numChildren - 3);
         super.configUI();
         this.modifiersList.setMaxFit(true);
         btnAccept.label = LocalizationData.getName("reroll");
         this.lockedHint.visible = false;
         tabEnabled = true;
         btnAccept.enabled = false;
         if(_data)
         {
            this.wheels.visible = this.lockBackground.visible = false;
            this.wheels.playAnimation(false);
            TextFieldEx.setVerticalAlign(this.decriptionLabel,TextFieldEx.VALIGN_CENTER);
            trace("in:data::",this.labelText,this.labelChooseModifier,this.decriptionLabel,this.buttonCraft,this.buttonReroll,this.checkBoxRegularCost,this.checkBoxPremiumCost,this.sellerIcon);
            this.labelText.text = LocalizationData.getName("item_modification");
            this.labelChooseModifier.text = LocalizationData.getName("choose_modifier");
            // The window's rule line, in place of the game's st_modifier_reroll_description ("only one
            // modifier"): any modifier may be changed (the owner's rule of 2026-10-22).
            this.decriptionLabel.text = LocalizationData.getName("st_srp_reroll_description");
            // Skhid: no "only one attempt in 6 hours" line: silver rerolls have no wait
            // (items_rules: Reroll, the owner's rule of 2026-10-22); the line stays hidden.
            this.decriptionTimerLabel.visible = false;
            this.labelChooseModifier2.text = LocalizationData.getName("choose_modifier");
            // A change is paid in silver only: the game has no gold (the owner, 2026-11-08). Its
            // price, centred, in place of the silver checkbox (SilverPrice).
            this.fitDescription();
            this._price = new SilverPrice(this.checkBoxRegularCost,this.background.x + this.background.width / 2);
            this.checkBoxPremiumCost.visible = false;
            this.labelChooseModifier2.visible = this.modifiersList2.visible = false;
            this.itemRenderer.data = _data;
            _itemId = _data.itemId;
            if(!this._possible)
            {
               this._possible = new PossibleModifiers();
            }
            this._possible.item = _data;
            modifiers = _data.modifiers as Array;
            if(modifiers)
            {
               modifierCount = modifiers.length;
               options = [];
               iconContainer = IconContainer.getInstance("modifiers");
               i = 0;
               while(i < modifierCount)
               {
                  modifier = modifiers[i];
                  if(!modifier.isDefault)
                  {
                     options.push(optionOf(modifier,iconContainer));
                  }
                  i++;
               }
               trace("modifiersToReroll",modifierCount,options.length);
               this.modifiersList.dataProvider = new DataProvider(options);
            }
            this.modifiersList.addEventListener(IndexEvent.INDEX_CHANGE,this.checkAcceptButton);
            this.modifiersList.addEventListener(MouseEvent.MOUSE_OVER,this.onModifierOver);
            this.modifiersList.addEventListener(MouseEvent.ROLL_OUT,this.onListOut);
            this.modifiersList2.addEventListener(MouseEvent.MOUSE_OVER,this.onModifierOver);
            this.modifiersList2.addEventListener(MouseEvent.ROLL_OUT,this.onListOut);
            this.modifiersList2.addEventListener(IndexEvent.INDEX_CHANGE,this.checkAcceptButton);
            this.setChooseReollOptionState(false);
            var cursor:Object = RerollPreview.state(_itemId);
            if(cursor)
            {
               _rerollCost = cursor.cost;
               this._price.cost = _rerollCost;
               this._ready = !cursor.paid;
               if(cursor.mods) this.showModifiers({regular_cost:_rerollCost,modifiers:cursor.mods});
               if(cursor.choices)
               {
                  this.modifiersList.selectedIndex = cursor.index;
                  this._preview = cursor.choices;
                  this.displayOffer(this._preview);
               }
            }
         }
         this.checkAcceptButton();
      }
      
      public function updateReroll(newModifiers:Array) : void
      {
         var self:MessageRerollItem = this;
         if(RerollPreview.defer(_itemId,function():void { if(self.parent) self.updateReroll(newModifiers); })) return;
         this._preview = newModifiers;
         this.displayOffer(newModifiers);
      }

      private function displayOffer(newModifiers:Array) : void
      {
         this.lockWindow(false);
         var selectedModifier:uint = (this.modifiersList.selectedIndex);
         var modifiers:Array = newModifiers;
         var modifierCount:uint = modifiers.length;
         var iconContainer:IconContainer = IconContainer.getInstance("modifiers");
         var options:Array = [];
         var i:uint = 0;
         while(i < modifierCount)
         {
            options.push(optionOf(modifiers[i],iconContainer));
            i++;
         }
         this.showModifierSelection(selectedModifier,options);
      }
      
      public function updateModifiers(rerollData:Object) : void
      {
         var self:MessageRerollItem = this;
         if(RerollPreview.defer(_itemId,function():void { if(self.parent) self.showModifiers(rerollData); })) return;
         this.showModifiers(rerollData);
      }

      private function showModifiers(rerollData:Object) : void
      {
         this._ready = true;
         trace("modifiersToRerollUpgrade",rerollData);
         this._preview = null;
         closable = true;
         Util.logObject(rerollData);
         if(!this.rerollContainer.visible)
         {
            this.setChooseReollOptionState(false);
         }
         var modifiers:Array = rerollData.modifiers as Array;
         var modifierCount:uint;
         var options:Array;
         var iconContainer:IconContainer;
         var noneRerolled:Boolean;
         var rerolledIndex:int;
         var modifier:Object;
         var i:uint;
         this.lockWindow(false);
         _rerollCost = rerollData.regular_cost;
         if(this._price)
         {
            this._price.cost = this._rerollCost;
         }
         if(modifiers)
         {
            // The card's item: its modifications as the server has them now (after a choice
            // too), with the item kind's own, as the inventory composes them.
            _data.modifiers = modifiers.concat(_data.modifiersDefault ? _data.modifiersDefault : []);
            this._possible.item = _data;
            modifierCount = modifiers.length;
            options = [];
            iconContainer = IconContainer.getInstance("modifiers");
            noneRerolled = modifierCount > 0;
            rerolledIndex = -1;
            i = 0;
            while(i < modifierCount)
            {
               modifier = modifiers[i];
               if(modifier.was_rerolled_before)
               {
                  noneRerolled = false;
                  rerolledIndex = (i);
               }
               i++;
            }
            i = 0;
            // Skhid: every modifier may be changed, each any number of times (the owner's rule of
            // 2026-10-22); the one changed last is selected.
            while(i < modifierCount)
            {
               options.push(optionOf(modifiers[i],iconContainer));
               i++;
            }
            trace("modifiersToReroll",modifierCount,options.length,rerolledIndex,noneRerolled);
            this.modifiersList.dataProvider = new DataProvider(options);
            if(!noneRerolled && rerolledIndex != -1)
            {
               this.modifiersList.selectedIndex = rerolledIndex;
            }
         }
      }
      
      protected function checkAcceptButton(event:Event = null) : void
      {
         var selectedModifier:int;
         if(this.rerollContainer.visible)
         {
            selectedModifier = this.modifiersList.selectedIndex;
            if(selectedModifier == -1)
            {
               btnAccept.enabled = false;
               return;
            }
            btnAccept.enabled = this._ready && this._rerollCost <= PlayerInfo.genericMoney;
         }
         else
         {
            selectedModifier = this.modifiersList2.selectedIndex;
            if(selectedModifier == -1)
            {
               btnAccept.enabled = false;
            }
            else
            {
               btnAccept.enabled = true;
            }
         }
      }
      
      protected function showModifierSelection(selectedModifier:uint, options:Array) : void
      {
         this.setChooseReollOptionState(true);
         this.lockWindow(false);
         this.modifiersList2.dataProvider = new DataProvider(options);
         btnAccept.enabled = false;
      }
      
      // A row of the window's lists: a modification's icon and line, its range on hover (withRange),
      // and the property of its kind, which the possible modifiers' panel selects.
      private static function optionOf(modifier:Object, icons:IconContainer) : Object
      {
         return ModificationRolls.withRange({
            id:modifier.id,
            icon:icons.getIcon(modifier.icon),
            label:modifier.textValue,
            propId:(modifier.props && modifier.props.length ? uint(modifier.props[0].prop_id) : undefined)
         },modifier);
      }

      // What the item can roll (PossibleModifiers, docs/notes/possible-bonuses.md), right of the
      // window for as long as it is open (opening it is the ask, the owner 2026-12-02), beside the
      // item's modifiers, and while the offered ones (one to three) are shown beside them. The kind
      // of the row hovered (the item's or an offer) is selected, else that of the modifier being changed.
      private var _possible:PossibleModifiers;

      // The kind of the modifier being changed (the item's row selected), or none.
      private function selectChanged() : void
      {
         var index:int = this.modifiersList.selectedIndex;
         var options:Object = this.modifiersList.dataProvider;
         this._possible.select(options && index >= 0 && index < options.length ? options[index].propId : undefined);
      }

      private static function rowOf(target:Object) : ModificatorListRenderer
      {
         var at:DisplayObject = target as DisplayObject;
         while(at != null && !(at is ModificatorListRenderer))
         {
            at = at.parent;
         }
         return at as ModificatorListRenderer;
      }

      // A row of either list hovered: its kind selected.
      private function onModifierOver(e:MouseEvent) : void
      {
         var row:ModificatorListRenderer = rowOf(e.target);
         if(row != null && row.data != null)
         {
            this._possible.select(row.data.propId);
         }
      }

      // A list left: the changed one's kind selected again.
      private function onListOut(e:MouseEvent) : void
      {
         this.selectChanged();
      }

      // The description's panel fits its text, DESCRIPTION_MARGIN above and below (the owner, 2026-11-08:
      // "too much padding for that text", "from above and below"), and the price row moves up by what the
      // panel gives back. All of it in the window's coordinates: the panel (rerollContainer, at y 177) is
      // placed scaled (0.681 high), so it is measured with getBounds and sized through its own height;
      // the text box (y 186, about 70 high) is cut to its text. The stock layout is read once, so a
      // second setup of the window (configUI runs again) gives the same result.
      private static const DESCRIPTION_MARGIN:Number = 10;

      private var _stockPanel:Rectangle;

      private var _stockPriceY:Number;

      private function fitDescription() : void
      {
         if(this._stockPanel == null)
         {
            this._stockPanel = this.rerollContainer.getBounds(this);
            this._stockPriceY = this.checkBoxRegularCost.y;
         }
         var textHeight:Number = this.decriptionLabel.textHeight + 4;
         var panelHeight:Number = textHeight + 2 * DESCRIPTION_MARGIN;
         this.rerollContainer.height = panelHeight;
         this.rerollContainer.y += this._stockPanel.top - this.rerollContainer.getBounds(this).top;
         this.decriptionLabel.height = textHeight;
         this.decriptionLabel.y = this._stockPanel.top + DESCRIPTION_MARGIN;
         this.checkBoxRegularCost.y = this._stockPriceY - (this._stockPanel.height - panelHeight);
      }

      private function setChooseReollOptionState(choosing:Boolean) : void
      {
         this.rerollContainer.visible = !choosing;
         this.labelChooseModifier2.visible = choosing;
         this.modifiersList2.selectedIndex = -1;
         this.modifiersList2.visible = choosing;
         this.decriptionLabel.visible = !choosing;
         this._price.visible = !choosing;
         this.modifiersList.enabled = !choosing;
         // While the price shows, the window ends SilverPrice.GAP under it, as the upgrade window does (the
         // owner, 2026-11-08: "there is too much empty space after 200 silver"): the stock 392 left room for
         // the taller money choice.
         this.background.height = !choosing && this._price ? this._price.windowHeight : (!choosing ? 392 : 337);
         this.lockBackground.height = this.background.height;
         var buttonAreaHeight:int = 48;
         var backgroundBottom:int = this.background.height - 3;
         btnAccept.y = backgroundBottom + 4 - buttonAreaHeight;
         btnCancel.y = btnAccept.y;
         btnAccept.label = LocalizationData.getName(!choosing ? "btn_reroll_change_label" : "btn_reroll_choose_label");
         btnClose.enabled = !choosing;
         // Position the panel in the item's layout. The offers can change the dialog height.
         if(!choosing)
         {
            this._possible.show(this.background,this.modifiersList.y);
         }
         this.selectChanged();
      }
      
      private function lockWindow(locked:Boolean) : void
      {
         this.wheels.playAnimation(locked);
         this.wheels.visible = locked;
         this.lockBackground.visible = locked;
         mouseEnabled = !locked;
         mouseChildren = !locked;
         if(locked)
         {
            btnAccept.enabled = false;
         }
         else
         {
            this.checkAcceptButton();
         }
      }
      
      // The native menu accepts a tagged ID for predicted rows, or the stock slot
      // index when the source has supplied display data alone.
      private static function modifierArgument(id:uint, slot:uint) : uint
      {
         if(id == 0) return slot;
         return 0x80000000 | id;
      }

      override protected function onMessageAccept(event:ButtonEvent = null) : void
      {
         if(!btnAccept.enabled)
         {
            return;
         }
         var selectedModifier:uint = this.modifiersList.selectedIndex;
         var modifierIndex:uint;
         if(this.rerollContainer.visible)
         {
            modifierIndex = selectedModifier;
            trace("reroll_item_modifier",uint(_data.itemId),uint(modifierIndex));
            var old:uint = this.modifiersList.dataProvider[modifierIndex].id;
            this._preview = RerollPreview.reroll(_data,old);
            ExternalInterface.call("reroll_item_modifier",_itemId,modifierArgument(old,modifierIndex),uint(MoneyType.REGULAR));
            closable = false;
            if(this._preview)
            {
               var formatter:ItemFactory = new ItemFactory();
               for each(var offered:Object in this._preview) formatter.fillModifierDescription(offered);
               var cursor:Object = RerollPreview.state(_itemId);
               cursor.choices = this._preview;
               cursor.index = modifierIndex;
               RerollPreview.sent(_itemId,this._rerollCost);
               this.displayOffer(this._preview);
            }
            else
            {
               this._ready = false;
               this.checkAcceptButton();
            }
         }
         else
         {
            this.choose(this.modifiersList2.selectedIndex);
         }
      }

      private function choose(index:int) : void
      {
         var slot:int = this.modifiersList.selectedIndex;
         if(slot < 0 || !this._preview) return;
         var old:uint = this.modifiersList.dataProvider[slot].id;
         ExternalInterface.call("modifier_choosed",_itemId,modifierArgument(old,slot),uint(index));
         var cursor:Object = RerollPreview.state(_itemId);
         if(!cursor || !old)
         {
            this._preview = null;
            btnAccept.enabled = false;
            return;
         }
         var mods:Array = [];
         for each(var m:Object in _data.modifiers)
         {
            if(m.isDefault) continue;
            mods.push(m.id == old && index != RerollChoice.KEEP_OLD ? this._preview[index] : m);
         }
         cursor.paid = false;
         cursor.choices = null;
         cursor.mods = mods;
         RerollPreview.sent(_itemId,0);
         this.showModifiers({regular_cost:_rerollCost,modifiers:mods});
         this.modifiersList.selectedIndex = slot;
         this.checkAcceptButton();
      }

      // While the offered ones are shown the game's Cancel button (the stock label MessageAccept sets)
      // takes none of them: the item keeps its modification, the change stays paid. The server's
      // answer (83 46 08, the old one into itself) fills the window again, as after a choice.
      override protected function onMessageCancel(event:ButtonEvent = null) : void
      {
         if(this.rerollContainer.visible)
         {
            super.onMessageCancel(event);
            return;
         }
         if(event == null || event.currentTarget != btnCancel || this.modifiersList.selectedIndex < 0)
         {
            return;
         }
         this.choose(RerollChoice.KEEP_OLD);
      }
   }
}

