package survarium.controls
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.IndexEvent;
   import survarium.data.LocalizationData;
   
   public class TopMenu extends UIComponent
   {
      
      public var tabPage:ButtonBar;
      
      protected var sceneContainer:MovieClip;
      
      protected var currentUI:UIWindow;
      
      protected var locked:Boolean = false;
      
      public function TopMenu()
      {
         super();
         LocalizationData.addCallback(this.fill_windows,"character");
      }
      
      public function inventoryLocked() : Boolean
      {
         return this.locked;
      }
      
      public function lockInventory(param1:Boolean) : void
      {
         if(this.locked == param1)
         {
            return;
         }
         this.locked = param1;
         this.tabPage.dataProvider[1] = {
            "name":LocalizationData.getName("inventrory"),
            "icon":2,
            "enabled":!param1
         };
         if(this.tabPage.selectedIndex == 1 && param1 == true)
         {
            this.tabPage.selectedIndex = -1;
         }
         this.tabPage.dataProvider.invalidate();
      }
      
      protected function fill_windows(param1:String) : void
      {
         this.tabPage.dataProvider = new DataProvider([{
            "name":LocalizationData.getName("character"),
            "icon":1
         },{
            "name":LocalizationData.getName("inventrory"),
            "icon":2
         },{
            "name":LocalizationData.getName("missions"),
            "icon":3
         },{
            "name":LocalizationData.getName("map"),
            "icon":5,
            "enabled":false
         },{
            "name":LocalizationData.getName("clan"),
            "icon":4,
            "enabled":false
         },{
            "name":LocalizationData.getName("ranking"),
            "icon":6
         }]);
         this.tabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.changeActiveMenu);
      }
      
      protected function changeActiveMenu(param1:IndexEvent) : void
      {
         if(Boolean(MainScene.activePop) && Boolean(MainScene.activePop.closePopup))
         {
            MainScene.activePop.closePopup();
         }
         if(Boolean(this.currentUI) && this.currentUI.visible == true)
         {
            this.currentUI.removeEventListener(Event.CLOSE,this.onClose);
            this.currentUI.closeWindow();
            MainScene.activeWindow = null;
         }
         if(this.tabPage.selectedIndex == 0)
         {
            this.currentUI = this.sceneContainer["charWindow"];
         }
         else if(this.tabPage.selectedIndex == 1)
         {
            this.currentUI = this.sceneContainer["inventory_list"];
            this.sceneContainer["shop_list"].callTrader();
         }
         else if(this.tabPage.selectedIndex == 2)
         {
            this.currentUI = this.sceneContainer["questWindow"];
         }
         else if(this.tabPage.selectedIndex == 3)
         {
            this.currentUI = parent["questWindow"];
            parent["questWindow"].onActivate();
         }
         else if(this.tabPage.selectedIndex == 5)
         {
            this.currentUI = this.sceneContainer["ranking"];
            this.sceneContainer["ranking"].onActivate();
         }
         else
         {
            this.currentUI = null;
            MainScene.activeWindow = null;
         }
         if(this.currentUI)
         {
            MainScene.activeWindow = this.currentUI;
            if(Boolean(this.sceneContainer["victory_screen"]) && Boolean(this.sceneContainer["victory_screen"].parent))
            {
               this.sceneContainer.addChildAt(this.currentUI,Math.max(this.sceneContainer.getChildIndex(this.sceneContainer["victory_screen"]) - 1,0));
            }
            else
            {
               this.sceneContainer.addChild(this.currentUI);
            }
            this.currentUI.visible = true;
            this.currentUI.addEventListener(Event.CLOSE,this.onClose);
         }
         else
         {
            MainScene.activeWindow = null;
         }
      }
      
      protected function onClose(param1:Event) : void
      {
         this.currentUI.removeEventListener(Event.CLOSE,this.onClose);
         this.tabPage.selectedIndex = -1;
      }
      
      override protected function configUI() : void
      {
         this.sceneContainer = parent.parent as MovieClip;
         this.sceneContainer["shop_list"].visible = false;
         this.sceneContainer["charWindow"].visible = false;
         this.sceneContainer["inventory_list"].visible = false;
         this.sceneContainer["ranking"].visible = false;
      }
   }
}

