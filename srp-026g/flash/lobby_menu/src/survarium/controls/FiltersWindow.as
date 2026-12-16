package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ScrollBar;
   import scaleform.clik.controls.TileListSmoothR;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IListItemRenderer;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   import survarium.data.ShopFilters;
   import survarium.constants.Cursor;
   import survarium.constants.SuperCategory;
   
   public class FiltersWindow extends UIWindow
   {
      
      public var optionControl:OptionFilterControl;
      
      public var inventoryTabPage:ButtonBar;
      
      // Category IDs are game data. Magazine allocation has no browser tab.
      private static const TABS:Array = [SuperCategory.ALL,SuperCategory.EQUIPMENT,
         SuperCategory.WEAPONS,SuperCategory.ITEMS,SuperCategory.UPGRADES];
      private static const EQUIPMENT_FILTERS:int = 0;
      private static const WEAPON_FILTERS:int = 1;
      private static const ITEM_FILTERS:int = 2;
      private static const UPGRADE_FILTERS:int = 3;
      private static const NO_FILTERS:int = 4;

      public function selectCategoryTab(category:int) : void
      {
         var index:int = TABS.indexOf(category);
         if(index >= 0) inventoryTabPage.selectedIndex = index;
      }

      protected function get selectedCategory() : int
      {
         var index:int = inventoryTabPage.selectedIndex;
         return index < 0 ? SuperCategory.ALL : TABS[index];
      }

      public var mainTabBar:ButtonBar = new ButtonBar();
      
      public var sellersTabPage:ButtonBar;
      
      public var itemsTileList:TileListSmoothR;
      
      public var background:MovieClip;
      
      public var black_gradient:Sprite;
      
      public var label:TextField;
      
      public var scrollBar:ScrollBar;
      
      protected var _itemDescriptor:ItemDescriptor;
      
      private var _dragListener:Function;
      
      private var lastCategory:int = 0;
      
      private var lastSelectedIndex:int = 0;
      
      private var lastFilterIndexes:Array;
      
      public function FiltersWindow()
      {
         super();
         addEventListener(Event.RENDER,this.init);
      }
      
      override protected function configUI() : void
      {
         removeEventListener(Event.RENDER,this.configUI);
         LocalizationData.addCallback(this.onLocal,"filter_body_armor");
         this.itemsTileList.addEventListener(DragEvent.DRAG_START,this.dragCallback);
         this.itemsTileList.addEventListener(DragEvent.DRAG_END,this.dragCallback);
         this.itemsTileList.addEventListener(ListEvent.INDEX_CHANGE,this.onNewIndex);
         this.black_gradient.mouseEnabled = false;
         addEventListener(Event.RENDER,this.onStart);
      }
      
      public function forEachItem(callback:Function) : void
      {
      }
      
      public function fillSellers(sellers:Array) : void
      {
      }
      
      public function registerItemDescriptor(descriptor:ItemDescriptor) : void
      {
         _itemDescriptor = descriptor;
      }
      
      public function registerDragListener(listener:*) : void
      {
         _dragListener = listener;
      }
      
      public function focusCategory(category:int) : void
      {
         trace("focusCategory::",category,this.lastSelectedIndex);
         var rows:Array = categories();
         for(var index:int = 0; index < rows.length; ++index)
            rows[index].enabled = category == SuperCategory.NO_FOCUS || TABS[index] == category;
         this.inventoryTabPage.dataProvider = new DataProvider(rows);
         if(category != SuperCategory.NO_FOCUS)
         {
            lastCategory = this.inventoryTabPage.selectedIndex;
            lastSelectedIndex = this.itemsTileList.selectedIndex;
            lastFilterIndexes = this.optionControl.filterList.getSelectedPositions();
            selectCategoryTab(category);
            trace("getLastSelectedIndex",this.itemsTileList.selectedIndex,this.lastFilterIndexes);
         }
         else
         {
            this.inventoryTabPage.selectedIndex = this.lastCategory;
            this.itemsTileList.selectedIndex = this.lastSelectedIndex;
            trace("FC_selectPart::",this.itemsTileList.selectedIndex,"|",this.lastFilterIndexes);
            if(this.lastFilterIndexes && this.lastCategory > SuperCategory.ALL)
            {
               this.optionControl.filterList.selectPart(this.lastFilterIndexes,this.lastCategory - 1);
            }
         }
      }
      
      // A shop tab's filters (survarium.data.ShopFilters, the lobby's tables/survarium/data/ShopFilters.tsv),
      // each a new provider row with its tooltip's text.
      private static function filterRows(rows:Array) : Array
      {
         var list:Array = [];
         for each(var row:Object in rows)
            list.push({"icon":row.icon,"name":row.name,"tip":LocalizationData.getName(row.tip),"sucat":row.sucat,"selected":false});
         return list;
      }

      // The icon (FilterItem's itemIcon frame 300 + icon) a category's equipment, weapon or item filter
      // shows; -1 for a category no filter has.
      public static function filterIcon(category:uint) : int
      {
         for each(var list:Array in [ShopFilters.EQUIPMENT,ShopFilters.WEAPONS,ShopFilters.ITEMS])
            for each(var filter:Object in list)
               if(filter.sucat == category) return filter.icon;
         return -1;
      }
      
      private function onMouseLeave(event:Event) : void
      {
         ExternalInterface.call("set_mouse_cursor",Cursor.ARROW);
      }
      
      private function onLocal(localizedText:String) : void
      {
         this.init(null);
      }
      
      private function init(event:Event) : void
      {
         trace("FW::",this.optionControl,this.inventoryTabPage,this.itemsTileList);
         removeEventListener(Event.RENDER,this.init);
         this.optionControl.filterList.registerDataProvider(EQUIPMENT_FILTERS,new DataProvider(filterRows(ShopFilters.EQUIPMENT)));
         this.optionControl.filterList.registerDataProvider(WEAPON_FILTERS,new DataProvider(filterRows(ShopFilters.WEAPONS)));
         this.optionControl.filterList.registerDataProvider(ITEM_FILTERS,new DataProvider(filterRows(ShopFilters.ITEMS)));
         this.optionControl.filterList.registerDataProvider(UPGRADE_FILTERS,new DataProvider(filterRows(ShopFilters.UPGRADES)));
         this.optionControl.filterList.registerDataProvider(NO_FILTERS,new DataProvider([]));
         if(Boolean(this.mainTabBar))
         {
            this.mainTabBar.dataProvider = new DataProvider([{"name":LocalizationData.getName("shop_label")},{"name":LocalizationData.getName("inventory_label")}]);
         }
         trace("FW::2");
         this.inventoryTabPage.dataProvider = new DataProvider(categories());
         this.optionControl.filterList.setDataProvider(NO_FILTERS);
         this.inventoryTabPage.selectedIndex = SuperCategory.ALL;
         this.itemsTileList.selectedIndex = -1;
      }
      
      protected function hideME(event:Event) : void
      {
         visible = false;
      }
      
      protected function onStart(event:Event) : void
      {
         removeEventListener(Event.RENDER,this.onStart);
         this.configureInventoryTab();
      }
      
      protected function configureInventoryTab() : void
      {
         this.inventoryTabPage.selectedIndex = SuperCategory.ALL;
         this.sellersTabPage.selectedIndex = 0;
         this.inventoryTabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.changeInventoryFilter);
         this.optionControl.addEventListener(ListEvent.INDEX_CHANGE,this.changeInventoryFilterFromFilters);
      }
      
      private static function categories() : Array
      {
         return [
            {name:LocalizationData.getName("filter_all"),icon:1,index:1},
            {name:LocalizationData.getName("filter_equipment"),icon:2,index:2},
            {name:LocalizationData.getName("filter_weapons"),icon:3,index:4},
            {name:LocalizationData.getName("filter_items"),icon:5,index:3},
            {name:LocalizationData.getName("filter_upgrades"),icon:6,index:6}
         ];
      }

      protected function changeInventoryFilter(event:Event) : void
      {
         var index:int = inventoryTabPage.selectedIndex;
         this.optionControl.filterList.setDataProvider(index > 0 ? index - 1 : NO_FILTERS);
         if(this.optionControl.filterList)
         {
            this.optionControl.filterList.invalidate(InvalidationType.SIZE);
         }
         trace("FW:changeInventoryFilter");
         this.itemsTileList.selectedIndex = -1;
         this.itemsTileList.scrollBar.position = 0;
      }
      
      protected function dragCallback(event:DragEvent = null) : void
      {
         if(event && event.type == DragEvent.DRAG_START)
         {
            trace("FW:dragCallback");
            this.itemsTileList.selectedIndex = (event.dragTarget as IListItemRenderer).index;
         }
         if(this._dragListener is Function)
         {
            (this._dragListener as Function)(event);
         }
      }
      
      protected function changeInventoryFilterFromFilters(event:Event) : void
      {
      }
      
      protected function onNewIndex(event:ListEvent) : void
      {
      }
   }
}

