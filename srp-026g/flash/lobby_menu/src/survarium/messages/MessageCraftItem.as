package survarium.messages
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import survarium.player.LocalPlayerProfile;
   import flash.text.TextField;
   import flash.ui.Keyboard;
   import flash.utils.getDefinitionByName;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IDragSlot;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.clik.managers.DragManager;
   import scaleform.clik.managers.InputDelegate;
   import scaleform.gfx.TextFieldEx;
   import survarium.buttons.CheckBoxValue;
   import survarium.buttons.ModificatorListRenderer;
   import survarium.constants.Colors;
   import survarium.constants.Events;
   import survarium.controls.InventoryList;
   import survarium.controls.Message;
   import survarium.controls.Modals;
   import survarium.controls.PlayerInfo;
   import survarium.controls.SilverPrice;
   import survarium.controls.SrvContextMenu;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.item.ItemFactory;
   import survarium.item.PossibleModifiers;
   import survarium.constants.CraftResult;
   import survarium.constants.ItemRank;
   import survarium.constants.MatchMakingState;
   import survarium.constants.MoneyType;
   
   import survarium.data.IconContainer;
   import survarium.item.ModificationRolls;
   import survarium.item.RerollPreview;
   public class MessageCraftItem extends MessageAccept
   {
      
      
      protected static var _regularCostArray:Array = [];
      
      protected static var _regularCost:uint;

      // The price, in place of the silver checkbox (SilverPrice): made with the window's data.
      private var _price:SilverPrice;
      
      public var background:MovieClip;
      
      public var buttonsBack:MovieClip;
      
      public var dragItemSlot1:MovieClip;
      
      public var dragItemSlot2:MovieClip;
      
      public var dragItemSlot3:MovieClip;
      
      public var lockBackground:MovieClip;
      
      public var rerollContainer:MovieClip;
      
      public var wheels:MovieClip;
      
      public var corners:MovieClip;
      
      public var craftTimer:MovieClip;
      
      public var checkBoxRegularCost:CheckBoxValue;
      
      public var checkBoxPremiumCost:CheckBoxValue;
      
      public var labelText:TextField;
      
      public var labelSuccessChance:TextField;
      
      public var labelFailChance:TextField;
      
      public var labelRegularMoney:TextField;
      
      public var labelGoldMoney:TextField;
      
      public var successChanceRegular:TextField;
      
      public var failChanceRegular:TextField;
      
      public var successChanceGold:TextField;
      
      public var failChanceGold:TextField;
      
      public var decriptionLabel:TextField;
      
      private var _matchState:int = 0;
      
      protected var _craftAvailable:Boolean = false;
      
      public var labelNewModifier:TextField;
      
      public var newModiferRenderer:ModificatorListRenderer;
      
      public function MessageCraftItem()
      {
         super();
         var rendererClass:Class = getDefinitionByName("SrvBasePDRenderer") as Class;
         if(!rendererClass)
         {
            return;
         }
         dragItemSlot1 = new rendererClass();
         dragItemSlot2 = new rendererClass();
         dragItemSlot3 = new rendererClass();
         var slotOffsetX:int = 25;
         this.dragItemSlot1.x = 24 + slotOffsetX;
         this.dragItemSlot1.y = 44;
         this.dragItemSlot2.x = 208 + slotOffsetX;
         this.dragItemSlot2.y = 44;
         this.dragItemSlot3.x = 112 + slotOffsetX;
         this.dragItemSlot3.y = 44;
         addChildAt(this.dragItemSlot1,numChildren - 3);
         addChildAt(this.dragItemSlot2,numChildren - 3);
         addChildAt(this.dragItemSlot3,numChildren - 3);
         // The item being upgraded and the donor keep the inventory's loadout badge: the
         // list leaves them out while they are in the slots (hideSlotted).
         this.dragItemSlot1.itemRenderer.showLoadouts = true;
         this.dragItemSlot2.itemRenderer.showLoadouts = true;
      }
      
      public static function setCraftRegularCost(costs:Array) : void
      {
         trace("setCraftRegularCost",costs);
         _regularCostArray = costs;
      }
      
      
      public function setMatchState(matchState:int) : void
      {
         var slotItem:ItemData;
         var removedEquipped:Boolean;
         trace("MCI::",this._matchState);
         _matchState = matchState;
         if(!parent)
         {
            return;
         }
         if(this._matchState == MatchMakingState.SEARCHING && !this.dragItemSlot3.visible)
         {
            removedEquipped = false;
            slotItem = this.dragItemSlot1.data;
            if(slotItem && slotItem.equipped)
            {
               removedEquipped = true;
               this.dragItemSlot1.data = null;
            }
            slotItem = this.dragItemSlot2.data;
            if(slotItem && slotItem.equipped)
            {
               removedEquipped = true;
               this.dragItemSlot2.data = null;
            }
            if(removedEquipped == true)
            {
               Message.showMessage("ok",LocalizationData.getName("craft_message_equipped_item"));
            }
            this.hideSlotted();
         }
      }
      
      override protected function cleanUp(event:Event = null) : void
      {
         InputDelegate.getInstance().removeEventListener(InputEvent.INPUT,this.onCraftEnter);
         this._enterPress = null;
         if(this._possible)
         {
            this._possible.dispose();
         }
         super.cleanUp();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         btnAccept.label = LocalizationData.getName("btn_item_craft");
         this.background.height = 415;
         this.rerollContainer.y += 1;
         this.removeChancePanel();
         this.updateLayout();
         tabEnabled = true;
         btnAccept.enabled = false;
         if(_data)
         {
            trace("in:data::",this.newModiferRenderer,this.labelNewModifier);
            this._price = new SilverPrice(this.checkBoxRegularCost,this.background.x + this.background.width / 2);
            this.background.height = this._price.windowHeight;
            this.updateLayout();
            this.lockWindow(false);
            this.craftTimer.visible = false;
            this.newModiferRenderer.visible = false;
            this.labelNewModifier.visible = false;
            TextFieldEx.setVerticalAlign(this.decriptionLabel,TextFieldEx.VALIGN_CENTER);
            if(this.dragItemSlot1)
            {
               this.dragItemSlot1.label = LocalizationData.getName("item_craft_main_slot");
            }
            if(this.dragItemSlot2)
            {
               this.dragItemSlot2.label = LocalizationData.getName("item_craft_donor_slot");
            }
            this.dragItemSlot1.dragEnabled = true;
            this.labelText.text = LocalizationData.getName("item_craft_label");
            // No gold column either (removeChancePanel hides the rest of the panel).
            this.labelGoldMoney.visible = false;
            this.successChanceGold.visible = false;
            this.failChanceGold.visible = false;
            this.checkBoxPremiumCost.visible = false;
            this.dragItemSlot1.selected = false;
            this.dragItemSlot2.selected = false;
            this.dragItemSlot3.selected = false;
            this.dragItemSlot2.data = null;
            this.dragItemSlot1.addEventListener(Events.DROPED_IN,this.onPaperDollSlot);
            this.dragItemSlot2.addEventListener(Events.DROPED_IN,this.onPaperDollSlot);
            this.dragItemSlot1.addEventListener(MouseEvent.ROLL_OVER,this.onSlotOver);
            this.dragItemSlot2.addEventListener(MouseEvent.ROLL_OVER,this.onSlotOver);
            this.dragItemSlot1.addEventListener(MouseEvent.ROLL_OUT,this.onSlotOut);
            this.dragItemSlot2.addEventListener(MouseEvent.ROLL_OUT,this.onSlotOut);
            this.dragItemSlot1.addEventListener(MouseEvent.MOUSE_DOWN,this.onSlotDown);
            this.dragItemSlot2.addEventListener(MouseEvent.MOUSE_DOWN,this.onSlotDown);
            this.dragItemSlot1.addEventListener(MouseEvent.CLICK,this.onSlotClick);
            this.dragItemSlot2.addEventListener(MouseEvent.CLICK,this.onSlotClick);
            this.dragItemSlot1.dispatchEvent(new Event(Events.DROPED_IN));
            if(!this._possible)
            {
               this._possible = new PossibleModifiers();
            }
            this.dragItemSlot1.addEventListener(MouseEvent.ROLL_OVER,this.onPossibleOver);
            this.dragItemSlot3.addEventListener(MouseEvent.ROLL_OVER,this.onPossibleOver);
            this.dragItemSlot1.addEventListener(MouseEvent.ROLL_OUT,this.onPossibleOut);
            this.dragItemSlot3.addEventListener(MouseEvent.ROLL_OUT,this.onPossibleOut);
            this.dragItemSlot3.dragEnabled = false;
            this.dragItemSlot3.visible = false;
            this._price.cost = _regularCost;
         }
         this.updateCraftChance();
         this.checkAcceptButton();
         // Donor selection leaves focus on the list. Take Enter before
         // CLIK sends it to the focused control, including btnAccept itself.
         InputDelegate.getInstance().addEventListener(InputEvent.INPUT,this.onCraftEnter,false,1,true);
      }

      private var _enterPress:Object;

      // One click on release, only for the same pair or result that was
      // ready at key-down. Holding Enter cannot also accept Continue.
      private function onCraftEnter(event:InputEvent) : void
      {
         if(event.details.code != Keyboard.ENTER || event.details.value == InputValue.KEY_HOLD)
         {
            return;
         }
         var press:Object = this._enterPress;
         this._enterPress = null;
         if(event.handled || !stage || !visible || Modals.top() !== this || stage.focus is TextField ||
            MainScene.activePop != null || Message.isAnyMessage() != -1 || SrvContextMenu.visisble)
         {
            return;
         }
         event.handled = true;
         event.stopImmediatePropagation();
         if(event.details.ctrlKey || event.details.altKey || DragManager.inDrag() || this.wheels.visible ||
            !btnAccept.enabled || !btnAccept.visible)
         {
            return;
         }
         var main:Object = this.dragItemSlot1.data;
         var donor:Object = this.dragItemSlot2.data;
         var result:Boolean = this.dragItemSlot3.visible;
         if(!result && (!main || !donor))
         {
            return;
         }
         if(event.details.value == InputValue.KEY_DOWN)
         {
            this._enterPress = {main:main,donor:donor,result:result};
         }
         else if(event.details.value == InputValue.KEY_UP && press && press.main === main && press.donor === donor && press.result == result)
         {
            btnAccept.dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
         }
      }
      
      // An upgrade always succeeds (the owner, 2026-11-08: "make it 100% always", "remove the text
      // completely", "it is just two weapons, silver and buttons"): before it, the window holds the two
      // slots, the price and the buttons. The panel under the slots (its text, the chances and their
      // column) is hidden, the price moves up to where the panel began and the window closes up by
      // as much; the top stays. The result view (fillCraftedItem) shows the panel again.
      private function removeChancePanel() : void
      {
         // The price's text GAP under the slots (SilverPrice puts its text where the checkbox's was).
         var slotsBottom:Number = this.dragItemSlot1.y + this.dragItemSlot1.height;
         var up:Number = this.checkBoxRegularCost.y + this.checkBoxRegularCost.textFieldValue.y - slotsBottom - SilverPrice.GAP;
         this.rerollContainer.visible = false;
         this.decriptionLabel.visible = false;
         this.labelSuccessChance.visible = this.successChanceRegular.visible = false;
         this.labelFailChance.visible = this.failChanceRegular.visible = false;
         this.labelRegularMoney.visible = false;
         this.checkBoxRegularCost.y -= up;
      }
      
      private function updateLayout() : void
      {
         var buttonAreaHeight:int = 48;
         var backgroundBottom:int = this.background.height - 3;
         this.lockBackground.height = this.background.height;
         btnAccept.y = backgroundBottom + 4 - buttonAreaHeight;
         btnCancel.y = btnAccept.y;
      }
      
      public function get choosingItems() : Boolean
      {
         return parent != null && visible && !this.wheels.visible && !this.dragItemSlot3.visible;
      }

      // Donor targets the right slot explicitly. A double-click fills the
      // left one first. Use the same drop and validation as dragging a copy.
      public function placeItem(item:ItemData, donor:Boolean) : void
      {
         var slot:IDragSlot = (donor || this.dragItemSlot1.data ? this.dragItemSlot2 : this.dragItemSlot1) as IDragSlot;
         slot.handleDropEvent(new DragEvent(DragEvent.DROP,item,null,slot,null));
      }

      private function onPaperDollSlot(event:Event) : void
      {
         var droppedItem:ItemData;
         trace("onPaperDollSlot",event.target);
         trace("items",this.dragItemSlot1.data ? this.dragItemSlot1.data.itemId : null,this.dragItemSlot2.data ? this.dragItemSlot2.data.itemId : null);
         if(event.target.data)
         {
            droppedItem = event.target.data;
            trace("dropData::",droppedItem.name,droppedItem.equipped);
            if(droppedItem.equipped && this._matchState == MatchMakingState.SEARCHING)
            {
               Message.showMessage("ok",LocalizationData.getName("craft_message_equipped_item"));
               event.target.data = null;
            }
            else if(droppedItem.rank >= ItemRank.MAX)
            {
               Message.showMessage("ok",LocalizationData.getName("craft_message_modifers_count"));
               event.target.data = null;
            }
         }
         if(this.dragItemSlot2.data && this.dragItemSlot1.data)
         {
            if(this.dragItemSlot2.data.itemId == this.dragItemSlot1.data.itemId)
            {
               if(event.target == this.dragItemSlot1)
               {
                  this.dragItemSlot2.data = null;
               }
               else
               {
                  this.dragItemSlot1.data = null;
               }
            }
            // A donor the server refuses (ItemFactory.isCraftDonor): one
            // of another item.
            else if(!ItemFactory.isCraftDonor(this.dragItemSlot2.data.dictId,this.dragItemSlot1.data.dictId))
            {
               Message.showMessage("ok",LocalizationData.getName("cannot_craft_item"));
               this.dragItemSlot2.data = null;
            }
         }
         this.hideSlotted();
         this.updateCraftChance();
         this.checkAcceptButton();
      }
      
      protected function updateCraftChance() : void
      {
         var mainItem:ItemData = this.dragItemSlot1.data;
         var donorItem:ItemData = this.dragItemSlot2.data;
         var mainRank:uint;
         var donorRank:uint;
         var costLevel:uint;
         _craftAvailable = true;
         if(!mainItem || !donorItem)
         {
            mainRank = 0;
            donorRank = 0;
            _craftAvailable = false;
         }
         else
         {
            mainRank = mainItem.rank;
            donorRank = donorItem.rank;
            if(mainRank < donorRank)
            {
               _craftAvailable = false;
               this.onWrongModifiers();
            }
         }
         if(mainItem || donorItem)
         {
            costLevel = mainItem ? mainItem.itemLevel : (donorItem ? donorItem.itemLevel : 0);
            _regularCost = _regularCostArray[costLevel];
         }
         else
         {
            _regularCost = 0;
         }
         if(this._price)
         {
            this._price.cost = _regularCost;
         }
      }
      
      public function onDrag(event:DragEvent) : void
      {
         trace("UW::onDrag",event);
         if(event == null || event.dragData == null)
         {
            return;
         }
         if(event.type == "dragStart")
         {
            this.dragItemSlot2.highlighted = true;
            this.dragItemSlot1.highlighted = true;
         }
         else
         {
            this.dragItemSlot2.highlighted = false;
            this.dragItemSlot1.highlighted = false;
         }
      }
      
      protected function checkAcceptButton(event:Event = null) : void
      {
         var canCraft:Boolean = true;
         var mainItem:ItemData;
         var donorItem:ItemData;
         if(this.dragItemSlot1.data && this.dragItemSlot2.data)
         {
            mainItem = this.dragItemSlot1.data;
            donorItem = this.dragItemSlot2.data;
            if(mainItem.rank == ItemRank.MAX || donorItem.rank == ItemRank.MAX)
            {
               canCraft = false;
            }
            else if(PlayerInfo.genericMoney < _regularCost)
            {
               canCraft = false;
            }
         }
         btnAccept.enabled = this._craftAvailable && canCraft;
      }
      
      // The result view. An upgrade always adds a modification (the owner, 2026-11-08: "item upgrade
      // successfully after combining two items is unnecessary text", "since it is always succesful"): the
      // upgraded item and its new modification, no result text and no panel for one; the modification's
      // row moves up to where the panel began. A refused upgrade (CraftResult.FAILED) closes the window.
      // Replies may arrive after Continue opened the next craft on this weapon.
      public function acceptsResult(id:uint) : Boolean
      {
         return parent && this.dragItemSlot1.data && (!id || id == this.dragItemSlot1.data.itemId) &&
            (this.dragItemSlot3.visible || this.wheels.visible);
      }

      public function fillCraftedItem(craftedItem:Object, result:int, newModifier:Object) : void
      {
         var alreadyShown:Boolean = this.dragItemSlot3.visible;
         this.dragItemSlot3.data = craftedItem;
         this.dragItemSlot3.visible = true;
         this.dragItemSlot1.visible = this.dragItemSlot2.visible = false;
         this.labelNewModifier.text = LocalizationData.getName("new_modifier");
         this.labelNewModifier.textColor = Colors.SOFT_GRAY;
         this.newModiferRenderer.data = newModifier;
         this.newModiferRenderer.visible = newModifier != null;
         this.labelNewModifier.visible = true;
         this._price.visible = false;
         btnCancel.visible = false;
         btnAccept.x = (width - btnAccept.width) / 2;
         btnAccept.label = LocalizationData.getName("btn_craft_accept");
         var up:Number = alreadyShown ? 341 - this.background.height : Math.max(0,Math.min(this.labelNewModifier.y,this.newModiferRenderer.y) - this.rerollContainer.y);
         if(!alreadyShown)
         {
            this.labelNewModifier.y -= up;
            this.newModiferRenderer.y -= up;
         }
         this.background.height = 341 - up;
         this.updateLayout();
         this.lockWindow(false);
         if(result == CraftResult.FAILED)
         {
            Message.showMessage("ok",LocalizationData.getName("cannot_craft_item"));
            dispatchEvent(new Event("closeCraft"));
         }
         else
         {
            this.offerContinue();
         }
      }

      protected function dropItem() : void
      {
         this.dragItemSlot2.data = null;
         this.dragItemSlot2.dispatchEvent(new Event(Events.DROPED_IN));
      }
      
      protected function swapItems() : void
      {
         var mainItem:Object = this.dragItemSlot1.data;
         this.dragItemSlot1.data = this.dragItemSlot2.data;
         this.dragItemSlot2.data = mainItem;
         this.dragItemSlot2.dispatchEvent(new Event(Events.DROPED_IN));
      }
      
      protected function onWrongModifiers() : void
      {
         var messageData:Object = {
            text:LocalizationData.getName("craft_message_modifiers_difference"),
            onYes:this.swapItems,
            onNo:this.dropItem,
            label_ok:LocalizationData.getName("ok"),
            label_cancel:LocalizationData.getName("cancel")
         };
         Message.showMessage("apply",messageData,true);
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
      
      override protected function onMessageAccept(event:ButtonEvent = null) : void
      {
         if(!btnAccept.enabled)
         {
            return;
         }
         trace("onMessageAccept",this.dragItemSlot1.data,this.dragItemSlot2.data);
         if(this.dragItemSlot3.visible)
         {
            this.onContinue();
         }
         else if(this.dragItemSlot1.data && this.dragItemSlot2.data)
         {
            var main:ItemData = this.dragItemSlot1.data as ItemData;
            var offers:Array = RerollPreview.upgrade(main);
            // the fourth argument tells the exe whether the result is shown at once (patch 294): if not,
            // its answer (83 46 09) gives the movie the whole inventory, as the stock game does
            LocalPlayerProfile.itemCall("craft_item",this.dragItemSlot1.data.itemId,this.dragItemSlot2.data.itemId,uint(MoneyType.REGULAR),uint(offers ? 1 : 0));
            if(offers)
            {
               var result:ItemData = main.clone();
               var mod:Object = offers[0];
               var factory:ItemFactory = new ItemFactory();
               factory.fillModifierDescription(mod);
               result.modifiers = main.modifiers ? main.modifiers.concat([mod]) : [mod];
               result.rank = main.rank + 1;
               var display:Object = {icon:IconContainer.getInstance("modifiers").getIcon(mod.icon),label:mod.textValue};
               ModificationRolls.withRange(display,mod);
               RerollPreview.sent(main.itemId,_regularCost,this.dragItemSlot2.data.itemId,mod);
               this.fillCraftedItem(result,1,display);
            }
            else
            {
               this.lockWindow(true);
            }
            return;
         }
      }

      // The result had one button, "Ready", which closed the window. It has
      // two: Exit (Cancel, which the lobby wires to close it, as Ready did)
      // and Continue (the Ready button: the window again, for the same item,
      // upgraded, with an empty donor slot).
      private function offerContinue() : void
      {
         // The game's words: "Exit" (btn_exit_label) and "Continue"
         // (btn_go_to_online_store, the store dialog's own Continue).
         btnCancel.label = LocalizationData.getName("btn_exit_label");
         btnAccept.label = LocalizationData.getName("btn_go_to_online_store");
         btnCancel.visible = true;
         btnAccept.enabled = true;
         // The game's order (MessageApply, MessageAsk, MessageExit): the
         // accepting button left, Cancel right.
         var middle:Number = width / 2;
         btnAccept.x = middle - btnAccept.width - 4;
         btnCancel.x = middle + 4;
      }
      
      private function onContinue() : void
      {
         var main:Object = this.dragItemSlot1.data;
         var list:InventoryList = parent != null ? parent["inventory_list"] as InventoryList : null;
         dispatchEvent(new Event("closeCraft"));
         if(main == null || list == null)
         {
            return;
         }
         // The item as the inventory has it now, upgraded; one with three
         // modifications, or that cannot be crafted, ends here as Exit.
         var item:ItemData = list.getInventoryItem(main.itemId);
         // As the game's own Upgrade entry: owned and enabled.
         if(item == null || !item.enabled || item.rank >= ItemRank.MAX || !ItemFactory.isItemCraftable(item))
         {
            return;
         }
         list.setPrimaryItem(item);
         list.dispatchEvent(new Event(Events.CRAFFT_ITEM));
      }
      
      // The item a hovered list item is compared with while this window is open: the item being
      // upgraded (as upgraded, once the result shows); null while the window has none, and for
      // the item itself (craft-menu.md, "Comparing items").
      public function compareWith(item:Object) : Object
      {
         var main:Object = this.dragItemSlot1.data;
         if(main == null || item == null || item.itemId == main.itemId)
         {
            return null;
         }
         var result:ItemData = this.dragItemSlot3.visible ? this.dragItemSlot3.data as ItemData : null;
         if(result == null)
         {
            return main;
         }
         // The upgraded item as the inventory holds it: the result's own card is made from the
         // dictionary (no place, no id, no upgrades), which would read "Equipped" without its scope.
         var upgraded:ItemData = result.clone();
         upgraded.descriptor = main.descriptor;
         upgraded.itemId = main.itemId;
         upgraded.upgrades = main.upgrades;
         return upgraded;
      }

      // What an upgrade can add (PossibleModifiers, docs/notes/possible-bonuses.md), right of the
      // window while the item being upgraded is hovered, or the upgraded one, the new modification's
      // kind selected.
      private var _possible:PossibleModifiers;

      private function onPossibleOver(e:MouseEvent) : void
      {
         var slot:MovieClip = e.currentTarget as MovieClip;
         if(slot == null || slot.data == null)
         {
            this._possible.hide();
            return;
         }
         var added:Object = slot == this.dragItemSlot3 && this.newModiferRenderer.visible ? this.newModiferRenderer.data : null;
         this._possible.item = slot.data;
         this._possible.select(added && added.props && added.props.length ? added.props[0].prop_id : undefined);
         this._possible.show(this.background,slot.getBounds(this.background.parent).top);
      }

      private function onPossibleOut(e:MouseEvent) : void
      {
         this._possible.hide();
      }

      // The list leaves out the items in the slots, so it shows what is moved (still owned).
      private function hideSlotted() : void
      {
         var list:InventoryList = parent != null ? parent["inventory_list"] as InventoryList : null;
         if(list == null)
         {
            return;
         }
         var ids:Array = [];
         if(this.dragItemSlot1.data)
         {
            ids.push(this.dragItemSlot1.data.itemId);
         }
         if(this.dragItemSlot2.data)
         {
            ids.push(this.dragItemSlot2.data.itemId);
         }
         list.hideCraftSlotted(ids);
      }

      // A slot's item card for the lobby (craft-menu.md, "Comparing items"): ITEM_ROLL_OVER with
      // the slot's item, slotCompareWith the other slot's.
      private function onSlotOver(e:MouseEvent) : void
      {
         var slot:MovieClip = e.currentTarget as MovieClip;
         if(slot == null || slot.data == null || this.dragItemSlot3.visible)
         {
            return;
         }
         dispatchEvent(new ListEvent(ListEvent.ITEM_ROLL_OVER,false,false,-1,-1,-1,slot as IListItemRenderer,slot.data));
      }

      private function onSlotOut(e:MouseEvent) : void
      {
         dispatchEvent(new ListEvent(ListEvent.ITEM_ROLL_OUT,false,false,-1,-1,-1,e.currentTarget as IListItemRenderer,null));
      }

      // Where a press on a slot began, in its units: a press that moved more than the drag's 3
      // (DragSlot.handleMouseMove) is a drag of the donor, not a click.
      private var _slotDownX:Number = 0;

      private var _slotDownY:Number = 0;

      private function onSlotDown(e:MouseEvent) : void
      {
         this._slotDownX = (e.currentTarget as MovieClip).mouseX;
         this._slotDownY = (e.currentTarget as MovieClip).mouseY;
      }

      // A click (either button) on a slot's item: Buy, to buy another of the kind; the window stays
      // as it is (craft-menu.md, "Buy from the slots").
      private function onSlotClick(e:MouseEvent) : void
      {
         var slot:MovieClip = e.currentTarget as MovieClip;
         var list:InventoryList = parent != null ? parent["inventory_list"] as InventoryList : null;
         if(slot == null || slot.data == null || list == null || this.dragItemSlot3.visible)
         {
            return;
         }
         if(Math.abs(slot.mouseX - this._slotDownX) > 3 || Math.abs(slot.mouseY - this._slotDownY) > 3)
         {
            return;
         }
         list.showCraftSlotMenu(slot.data,this);
      }

      // The item a slot's card is compared with: the other slot's (the donor with the item being
      // upgraded, and the other way round); null while that one is empty.
      public function slotCompareWith(slot:Object) : Object
      {
         return slot == this.dragItemSlot1 ? this.dragItemSlot2.data : (slot == this.dragItemSlot2 ? this.dragItemSlot1.data : null);
      }

      // The item being upgraded or the donor.
      public function holds(itemId:uint) : Boolean
      {
         var main:Object = this.dragItemSlot1.data;
         var donor:Object = this.dragItemSlot2.data;
         return main != null && main.itemId == itemId || donor != null && donor.itemId == itemId;
      }
   }
}

