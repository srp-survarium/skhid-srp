package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Point;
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
   import survarium.data.IconContainer;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   
   public class FiltersWindow extends UIWindow
   {
      
      public var optionControl:OptionFilterControl;
      
      public var inventoryTabPage:ButtonBar;
      
      public var mainTabBar:ButtonBar;
      
      public var sellersTabPage:ButtonBar;
      
      public var itemsTileList:TileListSmoothR;
      
      public var background:MovieClip;
      
      public var black_gradient:Sprite;
      
      public var mover:Sprite;
      
      public var dragger:Sprite;
      
      public var borderLine:Sprite;
      
      public var label:TextField;
      
      public var scrollBar:ScrollBar;
      
      public var dragger0:Sprite;
      
      public var dragger1:Sprite;
      
      public var dragger2:Sprite;
      
      public var dragger3:Sprite;
      
      protected var _itemDescriptor:ItemDescriptor;
      
      private var dragPoint:Point = new Point();
      
      private var _iconContainer:IconContainer;
      
      private var _dragListener:Function;
      
      public function FiltersWindow()
      {
         super();
         addEventListener(Event.RENDER,this.init);
      }
      
      public static function getCategory(param1:int) : int
      {
         var _loc2_:int = param1;
         if(_loc2_ == 1 || _loc2_ == 2 || _loc2_ == 3 || _loc2_ == 4 || _loc2_ == 5 || _loc2_ == 6 || _loc2_ == 7)
         {
            return 1;
         }
         if(_loc2_ == 8 || _loc2_ == 13 || _loc2_ == 14 || _loc2_ == 15 || _loc2_ == 16 || _loc2_ == 17)
         {
            return 2;
         }
         if(_loc2_ == 9 || _loc2_ == 18 || _loc2_ == 19 || _loc2_ == 20 || _loc2_ == 21)
         {
            return 3;
         }
         return 4;
      }
      
      override protected function configUI() : void
      {
         this.dragger0.mouseEnabled = this.dragger1.mouseEnabled = this.dragger2.mouseEnabled = this.dragger3.mouseEnabled = false;
         removeEventListener(Event.RENDER,this.configUI);
         LocalizationData.addCallback(this.onLocal,"filter_body_armor");
         this.itemsTileList.addEventListener(DragEvent.DRAG_START,this.dragCallback);
         this.itemsTileList.addEventListener(DragEvent.DRAG_END,this.dragCallback);
         this.itemsTileList.addEventListener(ListEvent.INDEX_CHANGE,this.onNewIndex);
         this.black_gradient.mouseEnabled = false;
         addEventListener(Event.RENDER,this.onStart);
         if(this.background)
         {
            this.background.addEventListener(MouseEvent.MOUSE_DOWN,this.startMoveTop);
         }
         if(this.dragger0)
         {
            this.dragger0.addEventListener(MouseEvent.MOUSE_DOWN,this.startMove);
         }
         if(this.dragger1)
         {
            this.dragger1.addEventListener(MouseEvent.MOUSE_DOWN,this.startMove);
         }
         if(this.dragger2)
         {
            this.dragger2.addEventListener(MouseEvent.MOUSE_DOWN,this.startResize);
         }
         if(this.dragger3)
         {
            this.dragger3.addEventListener(MouseEvent.MOUSE_DOWN,this.startResize);
         }
         stage.addEventListener(Event.RESIZE,this.onStageResize);
      }
      
      override public function set x(param1:Number) : void
      {
         super.x = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set width(param1:Number) : void
      {
         this.background.width = param1;
         this.itemsTileList.width = param1 - 9;
         this.itemsTileList.setSize(param1 - 9,this.itemsTileList.height);
         this.dragger1.x = param1 - 10;
         this.dragger3.x = param1 - 10;
         btn_close.x = param1 - 3 - btn_close.width;
         btn_close2.x = param1 - 3 - btn_close2.width;
         this.scrollBar.x = param1 - 19;
         this.black_gradient.width = param1 - 45;
         this.black_gradient.alpha = 0;
         this.black_gradient.mouseEnabled = false;
      }
      
      override public function set height(param1:Number) : void
      {
         this.background.height = param1;
         var _loc2_:int = 301;
         this.itemsTileList.height = param1 - _loc2_;
         this.itemsTileList.setSize(this.itemsTileList.width,param1 - _loc2_);
         this.dragger2.y = param1 - 10;
         this.dragger3.y = param1 - 10;
         btn_close2.y = param1 - 3 - btn_close2.width;
         this.black_gradient.y = this.background.height - this.black_gradient.height - 3;
         MainScene.layout.reflow();
      }
      
      public function forEachItem(param1:Function) : void
      {
      }
      
      public function fillSellers(param1:Array) : void
      {
      }
      
      public function registerItemDescriptor(param1:ItemDescriptor) : void
      {
         this._itemDescriptor = param1;
      }
      
      public function registerDragListener(param1:*) : void
      {
         this._dragListener = param1;
      }
      
      private function onStageResize(param1:Event) : void
      {
         this.dragPoint = new Point(mouseX,mouseY);
         this.chMove(null);
         trace("WINDOW_STAGE_RESIZE::",layoutData.offsetV,layoutData.offsetH,MainScene.stageHeight);
      }
      
      private function onMouseLeave(param1:Event) : void
      {
         ExternalInterface.call("set_mouse_cursor",1);
      }
      
      private function onMouseMove(param1:Event) : void
      {
         if(mouseY < 30 && param1.target === this.background || param1.target === this.dragger0 || param1.target === this.dragger1)
         {
            ExternalInterface.call("set_mouse_cursor",7);
         }
         else if(param1.target === this.dragger2)
         {
            ExternalInterface.call("set_mouse_cursor",8);
         }
         else if(param1.target === this.dragger3)
         {
            ExternalInterface.call("set_mouse_cursor",9);
         }
         else
         {
            ExternalInterface.call("set_mouse_cursor",1);
         }
      }
      
      private function startResize(param1:Event) : void
      {
         this.dragPoint = new Point(mouseX,mouseY);
         stage.addEventListener(MouseEvent.MOUSE_MOVE,this.chResize);
         stage.addEventListener(MouseEvent.MOUSE_UP,this.stopResize);
      }
      
      private function startMoveTop(param1:Event) : void
      {
         if(mouseY < 30)
         {
            this.startMove(param1);
         }
      }
      
      private function startMove(param1:Event) : void
      {
         this.dragPoint = new Point(mouseX,mouseY);
         stage.addEventListener(MouseEvent.MOUSE_MOVE,this.chMove);
         stage.addEventListener(MouseEvent.MOUSE_UP,this.stopMove);
      }
      
      private function stopMove(param1:MouseEvent) : void
      {
         stage.removeEventListener(MouseEvent.MOUSE_MOVE,this.chMove);
         stage.removeEventListener(MouseEvent.MOUSE_UP,this.stopMove);
         ExternalInterface.call("set_mouse_cursor",1);
      }
      
      private function stopResize(param1:MouseEvent) : void
      {
         stage.removeEventListener(MouseEvent.MOUSE_MOVE,this.chResize);
         stage.removeEventListener(MouseEvent.MOUSE_UP,this.stopResize);
         ExternalInterface.call("set_mouse_cursor",1);
      }
      
      private function chMove(param1:MouseEvent) : void
      {
      }
      
      private function chResize(param1:MouseEvent) : void
      {
         var _loc3_:int = 0;
         var _loc2_:int = int(MainScene.stageWidth / 2 / this.itemsTileList.columnWidth) * this.itemsTileList.columnWidth + 30;
         trace("maxSize:",_loc2_,this.itemsTileList.columnWidth * 5,this.dragPoint.x);
         var _loc4_:int = Math.max(mouseY,this.itemsTileList.rowHeight * 2 + 36);
         var _loc5_:uint = 36 + 82;
         var _loc6_:uint = int((MainScene.stageHeight - 100) / this.itemsTileList.rowHeight) * this.itemsTileList.rowHeight;
         if(this.dragPoint.x < 80)
         {
            _loc3_ = Math.max(mouseX,Math.min(this.itemsTileList.width - _loc2_,0));
            _loc3_ = Math.min(_loc3_,this.itemsTileList.width - this.itemsTileList.columnWidth * 3);
         }
         else
         {
            _loc3_ = Math.max(mouseX,this.itemsTileList.columnWidth * 3);
            _loc3_ = Math.min(_loc3_,_loc2_);
         }
         _loc4_ = Math.min(_loc4_,_loc6_);
         var _loc7_:int = this.dragPoint.x - _loc3_;
         var _loc8_:int = this.dragPoint.y - _loc4_;
         trace("CHECK_RESIZE:","pos:",_loc3_,"mx:",mouseX,"drag:",this.dragPoint.x,"min_z:",this.itemsTileList.columnWidth * 3,"diff:",_loc7_);
         if(Math.abs(_loc7_) > this.itemsTileList.columnWidth)
         {
            _loc7_ = int(_loc7_ / this.itemsTileList.columnWidth) * this.itemsTileList.columnWidth;
            if(this.dragPoint.x < 80)
            {
               this.width = this.background.width + _loc7_;
               this.x = x - _loc7_;
            }
            else
            {
               this.width = this.background.width - _loc7_;
            }
         }
         if(Math.abs(_loc8_) > this.itemsTileList.rowHeight)
         {
            _loc8_ = int(_loc8_ / this.itemsTileList.rowHeight) * this.itemsTileList.rowHeight;
            this.dragPoint.y -= _loc8_;
            this.height = this.background.height - _loc8_;
         }
      }
      
      private function onLocal(param1:String) : void
      {
         this.init(null);
      }
      
      private function init(param1:Event) : void
      {
         removeEventListener(Event.RENDER,this.init);
         this.optionControl.filterList.registerDataProvider(0,new DataProvider([{
            "icon":0,
            "name":"bronya",
            "tip":LocalizationData.getName("filter_body_armor"),
            "sucat":3,
            "selected":true
         },{
            "icon":1,
            "name":"kaska",
            "tip":LocalizationData.getName("filter_helmet"),
            "sucat":1,
            "selected":true
         },{
            "icon":2,
            "name":"perchatka",
            "tip":LocalizationData.getName("filter_gloves"),
            "sucat":6,
            "selected":true
         },{
            "icon":3,
            "name":"obuv",
            "tip":LocalizationData.getName("filter_boots"),
            "sucat":7,
            "selected":true
         },{
            "icon":4,
            "name":"nogi",
            "tip":LocalizationData.getName("filter_pants"),
            "sucat":5,
            "selected":true
         },{
            "icon":5,
            "name":"maska",
            "tip":LocalizationData.getName("filter_mask"),
            "sucat":2,
            "selected":true
         },{
            "icon":6,
            "name":"snaryazhenie",
            "tip":LocalizationData.getName("filter_rig"),
            "sucat":4,
            "selected":true
         }]));
         this.optionControl.filterList.registerDataProvider(1,new DataProvider([{
            "icon":7,
            "name":"pistolet",
            "tip":LocalizationData.getName("filter_pistol"),
            "sucat":17,
            "selected":true
         },{
            "icon":8,
            "name":"gungun",
            "tip":LocalizationData.getName("filter_submachine_gun"),
            "sucat":15,
            "selected":true
         },{
            "icon":9,
            "name":"avtomat",
            "tip":LocalizationData.getName("filter_assault_rifle"),
            "sucat":8,
            "selected":true
         },{
            "icon":10,
            "name":"pulemet",
            "tip":LocalizationData.getName("filter_machine_gun"),
            "sucat":16,
            "selected":true
         },{
            "icon":11,
            "name":"drobovik",
            "tip":LocalizationData.getName("filter_shotgun"),
            "sucat":14,
            "selected":true
         },{
            "icon":12,
            "name":"snaiperka",
            "tip":LocalizationData.getName("filter_sniper_rifle"),
            "sucat":13,
            "selected":true
         }]));
         this.optionControl.filterList.registerDataProvider(2,new DataProvider([{
            "icon":13,
            "name":"ammo_1",
            "tip":LocalizationData.getName("filter_ammo_pistol"),
            "sucat":20,
            "selected":true
         },{
            "icon":15,
            "name":"ammo_3",
            "tip":LocalizationData.getName("filter_ammo_assault_rifle"),
            "sucat":9,
            "selected":true
         },{
            "icon":16,
            "name":"ammo_4",
            "tip":LocalizationData.getName("filter_ammo_machine_gun"),
            "sucat":21,
            "selected":true
         },{
            "icon":17,
            "name":"ammo_5",
            "tip":LocalizationData.getName("filter_ammo_shotgun"),
            "sucat":19,
            "selected":true
         },{
            "icon":18,
            "name":"ammo_6",
            "tip":LocalizationData.getName("filter_ammo_sniper_rifle"),
            "sucat":18,
            "selected":true
         }]));
         this.optionControl.filterList.registerDataProvider(3,new DataProvider([{
            "icon":20,
            "name":"medkit",
            "tip":LocalizationData.getName("filter_medkit"),
            "sucat":10,
            "selected":true
         },{
            "icon":21,
            "name":"traps",
            "tip":LocalizationData.getName("filter_mine"),
            "sucat":11,
            "selected":true
         },{
            "icon":19,
            "name":"grenade",
            "tip":LocalizationData.getName("filter_grenade"),
            "sucat":24,
            "selected":true
         }]));
         this.optionControl.filterList.registerDataProvider(4,new DataProvider());
         if(this.mainTabBar)
         {
            this.mainTabBar.dataProvider = new DataProvider([{"name":LocalizationData.getName("shop_label")},{"name":LocalizationData.getName("inventory_label")}]);
         }
         this.inventoryTabPage.dataProvider = new DataProvider([{
            "name":LocalizationData.getName("filter_all"),
            "index":1
         },{
            "name":LocalizationData.getName("filter_equipment"),
            "index":2
         },{
            "name":LocalizationData.getName("filter_weapons"),
            "index":4
         },{
            "name":LocalizationData.getName("filter_ammo"),
            "index":5
         },{
            "name":LocalizationData.getName("filter_items"),
            "index":3
         },{
            "name":LocalizationData.getName("filter_upgrades"),
            "index":6,
            "enabled":false
         }]);
         this.optionControl.filterList.setDataProvider(4);
         this.inventoryTabPage.selectedIndex = 0;
         this.itemsTileList.selectedIndex = -1;
      }
      
      protected function hideME(param1:Event) : void
      {
         visible = false;
      }
      
      protected function onStart(param1:Event) : void
      {
         removeEventListener(Event.RENDER,this.onStart);
         this.configureInventoryTab();
      }
      
      protected function configureInventoryTab() : void
      {
         this.inventoryTabPage.selectedIndex = 0;
         this.sellersTabPage.selectedIndex = 0;
         this.inventoryTabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.changeInventoryFilter);
         this.optionControl.addEventListener(ListEvent.INDEX_CHANGE,this.changeInventoryFilterFromFilters);
         this.black_gradient.alpha = 0;
      }
      
      protected function changeInventoryFilter(param1:Event) : void
      {
         trace("updateCurrentDatProvider");
         if(this.inventoryTabPage.selectedIndex == 1)
         {
            this.optionControl.filterList.setDataProvider(0);
         }
         else if(this.inventoryTabPage.selectedIndex == 2)
         {
            this.optionControl.filterList.setDataProvider(1);
         }
         else if(this.inventoryTabPage.selectedIndex == 3)
         {
            this.optionControl.filterList.setDataProvider(2);
         }
         else if(this.inventoryTabPage.selectedIndex == 4)
         {
            this.optionControl.filterList.setDataProvider(3);
         }
         else
         {
            this.optionControl.filterList.setDataProvider(4);
         }
         if(this.optionControl.filterList)
         {
            if(Boolean(this.optionControl.filterList.dataProvider) && Boolean(this.optionControl.filterList.dataProvider.length))
            {
            }
            this.optionControl.filterList.invalidate(InvalidationType.SIZE);
         }
         trace("FW:changeInventoryFilter");
         this.itemsTileList.selectedIndex = -1;
      }
      
      protected function dragCallback(param1:DragEvent = null) : void
      {
         if(Boolean(param1) && param1.type == DragEvent.DRAG_START)
         {
            trace("FW:dragCallback");
            this.itemsTileList.selectedIndex = (param1.dragTarget as IListItemRenderer).index;
         }
         if(this._dragListener is Function)
         {
            (this._dragListener as Function)(param1);
         }
      }
      
      protected function changeInventoryFilterFromFilters(param1:Event) : void
      {
      }
      
      protected function onNewIndex(param1:ListEvent) : void
      {
      }
   }
}

