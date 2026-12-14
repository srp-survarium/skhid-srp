package survarium.controls
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import survarium.data.LocalizationData;
   
   public class OptionFilterControl extends Sprite
   {
      
      public var btn_selectall:Button;
      
      public var btn_reset:Button;
      
      public var checkbox_enabled_items:Button;
      
      public var checkbox_all_traders:Button;
      
      public var filterList:FilterList;
      
      public var filterList2:FilterList;
      
      public var sortTab:ButtonBar;
      
      public var mask_symbol:Sprite;
      
      public var textField:TextField;
      
      protected var btn_show:Button;
      
      protected var _mask_step:int = -160;
      
      protected var sortTypes:Array = ["item_level","price"];
      
      public function OptionFilterControl()
      {
         super();
         mask = this.mask_symbol;
         this.mask_symbol.y = -this._mask_step;
         this.filterList.x += 3;
         this.filterList.width += 5;
         this.btn_reset.addEventListener(ButtonEvent.CLICK,this.onBtnResetClick);
         this.filterList.addEventListener(FilterList.NEW_DATA_PROVIDER,this.onNewFilters);
         LocalizationData.addCallback(this.onLocal,"sort_level");
      }
      
      private function updatePos(param1:Event = null) : void
      {
         x = int(x * MainScene.scaleFactor) / MainScene.scaleFactor;
         y = int(y * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      private function onNewFilters(param1:Event) : void
      {
         if(!this.btn_show)
         {
            return;
         }
         if(this.filterList.dataProvider == null || this.filterList.dataProvider.length == 0)
         {
            this.btn_show.enabled = false;
            this.btn_show.alpha = 0.6;
            if(this.enabled)
            {
               this.btn_show.selected = false;
               this.btn_show.dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
               this.hide();
            }
         }
         else
         {
            this.btn_show.enabled = true;
            this.btn_show.alpha = 1;
         }
      }
      
      public function get enabled() : Boolean
      {
         return this.mask_symbol.y == 0;
      }
      
      public function getFilterOptions() : Object
      {
         var _loc1_:Array = this.filterList2.getSelectedIndexes();
         return {
            "weapons":(_loc1_.length > 1 || _loc1_.length == 0 ? 2 : this.filterList2.selectedIndex),
            "sortFirst":(this.sortTab.selectedIndex == 0 ? this.sortTypes[0] : this.sortTypes[1]),
            "sortSecond":(this.sortTab.selectedIndex == 0 ? this.sortTypes[1] : this.sortTypes[0]),
            "onlyOnabled":this.checkbox_enabled_items.selected,
            "allTraders":this.checkbox_all_traders.selected
         };
      }
      
      public function showWeaponsSort(param1:Boolean) : void
      {
         this.filterList2.visible = param1;
         this.filterList.x = param1 ? 88 : 60;
         this.btn_reset.x = int(this.filterList.x + this.filterList.width - this.btn_reset.width - 3);
         this.btn_reset.y = int(this.filterList.y + 2 * this.filterList.rowHeight);
      }
      
      public function setSortTab(param1:ButtonBar) : void
      {
         if(!param1)
         {
            return;
         }
         this.sortTab = param1;
         this.sortTab.dataProvider = new DataProvider(["",""]);
         this.sortTab.selectedIndex = 0;
         this.sortTab.addEventListener(IndexEvent.INDEX_CHANGE,this.onSortTypeChange);
      }
      
      public function setShowBtn(param1:Button) : void
      {
         if(!param1)
         {
            return;
         }
         this.btn_show = param1;
         this.btn_show.addEventListener(ButtonEvent.CLICK,this.onBtnShowClick);
         LocalizationData.addButton(this.btn_show,"sort_label");
      }
      
      public function setCheckBox(param1:Button) : void
      {
         this.checkbox_all_traders = param1;
         this.checkbox_all_traders.addEventListener(ButtonEvent.CLICK,this.onBtnClick);
         LocalizationData.addButton(this.checkbox_all_traders,"all_factions");
      }
      
      public function selectCategoty(param1:int) : void
      {
         var _loc2_:uint = 0;
         while(_loc2_ < this.filterList.dataProvider.length)
         {
            if(this.filterList.dataProvider[_loc2_].sucat == param1)
            {
               this.filterList.selectedIndex = _loc2_;
               return;
            }
            _loc2_++;
         }
      }
      
      public function show() : void
      {
         if(this.mask_symbol.y != 0)
         {
            this.mask_symbol.y = 0;
         }
         this.updatePos();
      }
      
      public function hide() : void
      {
         if(this.mask_symbol.y == 0)
         {
            this.mask_symbol.y = this._mask_step;
         }
      }
      
      public function onBtnSelectAllClick(param1:Event) : void
      {
         this.filterList.selectAll();
         this.filterList2.selectAll();
         dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
      }
      
      protected function onSortTypeChange(param1:Event) : void
      {
         dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
      }
      
      protected function onBtnClick(param1:Event) : void
      {
         dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
      }
      
      protected function onLocal(param1:String) : void
      {
         this.btn_reset.tooltipRendererName = "SrvProfileTipRenderer";
         this.btn_reset.data = {"name":LocalizationData.getName("sort_reset")};
         this.btn_reset.visible = true;
         this.btn_reset.alpha = 1;
         this.btn_reset.enabled = true;
         if(this.filterList2)
         {
            this.filterList2.dataProvider = new DataProvider([{
               "tip":LocalizationData.getName("one_handed"),
               "index":1,
               "selected":true
            },{
               "tip":LocalizationData.getName("two_handed"),
               "index":2,
               "selected":true
            }]);
         }
         if(this.sortTab)
         {
            this.sortTab.dataProvider = new DataProvider([LocalizationData.getName("sort_level"),LocalizationData.getName("sort_cost")]);
         }
      }
      
      protected function onBtnResetClick(param1:Event) : void
      {
         this.filterList.selectAll();
         if(this.filterList2.visible)
         {
            this.filterList2.selectAll();
         }
         this.checkbox_enabled_items.selected = false;
         this.checkbox_all_traders.selected = true;
         dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
      }
      
      protected function onBtnShowClick(param1:Event) : void
      {
         if(this.enabled)
         {
            this.hide();
         }
         else
         {
            this.show();
         }
      }
   }
}

