package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.controls.ButtonBar;
   import flash.text.TextFormat;
   import scaleform.clik.events.ButtonEvent;
   import survarium.Util;
   import survarium.data.LocalizationData;

   public class EquipmentHeader extends Sprite
   {
      private var menu:TopMenu;
      private var owned:SrvInventoryTabButton = new SrvInventoryTabButton();
      private var shop:SrvInventoryTabButton = new SrvInventoryTabButton();
      private var list:InventoryList;
      private var glow:MovieClip;
      private var factionGlow:MovieClip;
      private var coin:MovieClip = new HomeSilver();
      private var amount:TextField = new TextField();

      public function EquipmentHeader(list:InventoryList, menu:TopMenu)
      {
         super();
         this.menu = menu;
         name = "equipmentHeader";
         list.label.visible = false;
         list.background.y = -16;
         // Match the close button on the Character and Clan sheets.
         list.btnClose.x = 535;
         list.btnClose.y = 7;
         list.inventoryTabPage.itemRendererName = "SrvCategoryTab";
         this.list = list;
         list.editItemName = editItemName;
         list.sellDuplicatesButtonClass = SvButton2;
         // Category faces extend nine pixels before their registration
         // point. Their centres then line up with the five indicator lenses.
         list.inventoryTabPage.x = 15;
         list.inventoryTabPage.y = 54;
         list.inventoryTabPage.buttonWidth = 114;
         var gutter:int = list.itemsTileList.x;
         list.searchBounds = new Rectangle(gutter,0,list.background.width - 2 * gutter,0);
         list.checkbox_all_traders.x = 6;
         list.checkbox_all_traders.width = 95;
         list.sellerWidth = 95;
         list.sellersTabPage.buttonWidth = list.sellerWidth;
         list.sellersTabPage.x = 101;
         list.checkbox_all_traders.y = list.sellersTabPage.y = 126;
         list.optionControl.y = 173;
         glow = list.getChildByName("diod_light") as MovieClip;
         factionGlow = list.getChildByName("sellerLight") as MovieClip;
         factionGlow.mouseChildren = factionGlow.mouseEnabled = false;
         // Keep the register lights distinct from the white selected emblem.
         factionGlow.alpha = .58;
         glow.alpha = .66;
         glow.mouseChildren = glow.mouseEnabled = false;
         list.inventoryTabPage.addEventListener(IndexEvent.INDEX_CHANGE,light);
         list.sellersTabPage.addEventListener(IndexEvent.INDEX_CHANGE,light);
         // Select on the actual pressed tab, ahead of the animated button
         // group's release. Its release still supplies the native click sound.
         list.sellersTabPage.addEventListener(MouseEvent.MOUSE_DOWN,pressSeller,true);
         list.checkbox_all_traders.addEventListener(flash.events.Event.SELECT,light);
         light();
         list.addChild(this);
         // Start inside the plate so the top-left metal corner stays visible.
         x = 7;
         y = 6;
         for each(var tab:SrvInventoryTabButton in [shop,owned])
         {
            tab.name = tab == owned ? "owned" : "shop";
            addChild(tab);
            tab.focusable = false;
            tab.addEventListener(ButtonEvent.CLICK,choose);
         }
         shop.x = 185;
         // The balance is plain text in the title bar, separate from the
         // category buttons. Both it and the small coin ignore the mouse.
         addChild(coin);
         coin.mouseEnabled = coin.mouseChildren = false;
         coin.width = coin.height = 21;
         coin.y = 12;
         var format:TextFormat = list.label.getTextFormat();
         format.size = 17;
         format.color = 0xc8d9d9;
         format.align = "right";
         amount.defaultTextFormat = format;
         amount.embedFonts = list.label.embedFonts;
         amount.width = 118;
         amount.height = 26;
         amount.x = 398;
         amount.y = 10;
         amount.name = "silverAmount";
         amount.selectable = amount.mouseEnabled = false;
         addChild(amount);
         addEventListener(MouseEvent.MOUSE_DOWN,onHeaderPress);
         LocalizationData.addCallback(labels,"inventory_label");
      }

      private function editItemName(tile:DisplayObject, current:String, reset:Boolean, apply:Function) : void
      {
         var editor:InlineKitName = new InlineKitName(list,tile,173,current,reset,apply);
         editor.name = "itemRename";
      }

      private function pressSeller(e:MouseEvent) : void
      {
         var bar:ButtonBar = list.sellersTabPage;
         if(!bar.mouseChildren || !bar.enabled) return;
         for(var i:int = 0; i < bar.dataProvider.length; i++)
            if(e.target == bar.getButtonAt(i) && bar.getButtonAt(i).enabled)
            {
               bar.selectedIndex = i;
               return;
            }
      }

      private function light(e:flash.events.Event = null) : void
      {
         var category:int = Math.max(0,list.inventoryTabPage.selectedIndex);
         var seller:int = list.checkbox_all_traders.selected ? 0 : list.sellersTabPage.selectedIndex + 1;
         glow.x = 6 + category * 114 + 57 - 101;
         glow.y = -14;
         factionGlow.x = 6 + seller * 95 + 47.5 - 60;
         factionGlow.y = 86;
      }

      private function labels(text:String) : void
      {
         owned.data = {name:text.toUpperCase(),index:2};
         shop.data = {name:LocalizationData.getName("shop").toUpperCase(),index:1};
      }

      private function onHeaderPress(e:MouseEvent) : void
      {
         if(e.target != this) return;
         for each(var tab:SrvInventoryTabButton in [owned,shop])
            if(tab.enabled && tab.getBounds(this).contains(e.localX,e.localY))
            {
               tab.dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
               return;
            }
      }

      private function choose(e:ButtonEvent) : void
      {
         menu.selectActiveWindow(e.currentTarget == shop ? menu.SHOP_INDEX : menu.INV_INDEX);
      }

      public function refresh(page:int, canUse:Boolean, canShop:Boolean) : void
      {
         owned.enabled = canUse;
         shop.enabled = canShop;
         owned.selected = page != menu.SHOP_INDEX;
         shop.selected = page == menu.SHOP_INDEX;
      }

      public function set silver(value:uint) : void
      {
         amount.text = Util.getMoneyString(value).slice(0,-1);
         var fmt:TextFormat = amount.defaultTextFormat;
         while(amount.textWidth + 4 > amount.width && int(fmt.size) > 11)
         {
            fmt.size = int(fmt.size) - 1;
            amount.setTextFormat(fmt);
         }
         coin.x = Math.round(amount.x + amount.width - amount.textWidth - coin.width - 8);
      }
   }
}
