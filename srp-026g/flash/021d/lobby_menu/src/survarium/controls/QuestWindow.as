package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.EventDispatcher;
   import flash.events.MouseEvent;
   import flash.events.TimerEvent;
   import flash.text.TextField;
   import flash.utils.Timer;
   import flash.utils.getTimer;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ListItemRenderer;
   import scaleform.clik.controls.ScrollingList;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IDataRenderer;
   import scaleform.clik.interfaces.IListItemRenderer;
   import survarium.data.LocalizationData;
   
   public class QuestWindow extends UIWindow
   {
      
      protected static var _initTime:int = 0;
      
      protected static var _curTime:int = 0;
      
      protected static var _minuteTimer:Timer = new Timer(1000);
      
      protected static const _timerFactor:int = 1000 * 60;
      
      public var label:TextField;
      
      public var label_reputation:TextField;
      
      public var tabBar:ButtonBar;
      
      public var videoContent:MovieClip;
      
      public var questsContent:MovieClip;
      
      public var background:Sprite;
      
      public var dummy:MovieClip;
      
      public var btnAccept:Button;
      
      public var factionName:TextField;
      
      public var all_factions:Button;
      
      protected var _inventory:InventoryList;
      
      protected var _quests:Array = [];
      
      protected var _proposalQuests:Array = [];
      
      protected var _lastSelected:int = -1;
      
      protected var _external_renderer:IDataRenderer;
      
      public function QuestWindow()
      {
         super();
         _initTime = getTimer() / _timerFactor;
         _curTime = 0;
         _minuteTimer.delay = _timerFactor;
         _minuteTimer.start();
         _minuteTimer.addEventListener(TimerEvent.TIMER,this.timerStep,false,0,true);
         LocalizationData.addTextField(this.label,"quests_label");
         this.factionName.text = "";
         LocalizationData.addButton(this.all_factions,"all_quests");
         this._lastSelected = 0;
         this.questsContent.scrollListReputations.selectedIndex = 0;
         this.tabBar.visible = false;
         this.tabBar.mouseEnabled = false;
         this.tabBar.enabled = false;
         this.questsContent.scrollList.y += 2;
         this.questsContent.scrollList.x += 4;
         this.tabBar.addEventListener(IndexEvent.INDEX_CHANGE,this.onTabIndexChange);
         this.questsContent.scrollListReputations.addEventListener(ListEvent.INDEX_CHANGE,this.onReputationIndexChange);
         this.questsContent.scrollListReputations.addEventListener(ListEvent.ITEM_CLICK,this.onReputationIndexChange2);
         this.videoContent.visible = false;
         this.videoContent.mouseEnabled = false;
         removeChild(this.videoContent);
         this.questsContent.scrollList.y = -2;
         this.questsContent.scrollListReputations.height = 4 * this.questsContent.scrollListReputations.rowHeight;
      }
      
      public static function getTimerInstance() : Timer
      {
         return _minuteTimer;
      }
      
      public static function getTime() : int
      {
         return _curTime;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.all_factions.addEventListener(ButtonEvent.CLICK,this.resetFilter);
         this.all_factions.selected = true;
         this.questsContent.scrollList.addEventListener(Event.CONNECT,this.showProposalQuests);
      }
      
      private function showProposalQuests(param1:Event) : void
      {
         var _loc2_:ListItemRenderer = param1.target as ListItemRenderer;
         if(!_loc2_)
         {
            return;
         }
         var _loc3_:Object = _loc2_.data;
         if(!_loc3_)
         {
            return;
         }
         var _loc4_:Array = new Array();
         var _loc5_:int = 0;
         while(_loc5_ < this._proposalQuests.length)
         {
            if(_loc3_.faction_id == this._proposalQuests[_loc5_].faction_id)
            {
               _loc4_.push(this._proposalQuests[_loc5_]);
            }
            _loc5_++;
         }
         if(_loc4_.length == 0)
         {
            return;
         }
         var _loc6_:Object = {
            "proposals":_loc4_,
            "callerId":_loc3_.id
         };
         Message.showMessage(12,"quest_selector",_loc6_,true);
      }
      
      override public function set x(param1:Number) : void
      {
         super.x = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(param1:Number) : void
      {
         var _loc2_:int = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
         super.y = _loc2_;
         if(this._external_renderer)
         {
            (this._external_renderer as DisplayObject).y = _loc2_;
         }
         parent["squadList"].y = _loc2_;
      }
      
      override public function closeWindow(param1:Event = null) : void
      {
         trace("STOP_QUEST");
         super.closeWindow();
      }
      
      public function onActivate() : void
      {
         trace("START_QUEST");
         _minuteTimer.start();
         this.timerStep();
         _minuteTimer.dispatchEvent(new TimerEvent(TimerEvent.TIMER));
      }
      
      protected function timerStep(param1:Event = null) : void
      {
         _curTime = getTimer() / _timerFactor - _initTime;
      }
      
      protected function resetFilter(param1:ButtonEvent) : void
      {
         var _loc3_:IListItemRenderer = null;
         var _loc4_:uint = 0;
         var _loc5_:uint = 0;
         var _loc2_:ScrollingList = this.questsContent.scrollListReputations as ScrollingList;
         if(this.all_factions.selected == false)
         {
            _loc2_.removeEventListener(MouseEvent.MOUSE_UP,this.checkReskin);
            this._lastSelected = _loc2_.selectedIndex;
            _loc4_ = 0;
            while(_loc4_ < _loc2_.dataProvider.length)
            {
               _loc3_ = _loc2_.getRendererAt(_loc4_);
               if(_loc3_)
               {
                  _loc3_.selected = _loc4_ == _loc2_.selectedIndex;
               }
               _loc4_++;
            }
         }
         else
         {
            this._lastSelected = -1;
            _loc2_.addEventListener(MouseEvent.MOUSE_UP,this.checkReskin);
            _loc5_ = 0;
            while(_loc5_ < _loc2_.dataProvider.length)
            {
               _loc3_ = _loc2_.getRendererAt(_loc5_);
               if(Boolean(_loc3_) && Boolean(_loc3_.enabled))
               {
                  _loc3_.selected = true;
               }
               _loc5_++;
            }
         }
         this.filterQuests();
      }
      
      protected function checkReskin(param1:Event = null) : void
      {
         if(this.all_factions.selected)
         {
            this.all_factions.selected = false;
            this.resetFilter(null);
         }
      }
      
      protected function onReputationIndexChange2(param1:ListEvent) : void
      {
         this._lastSelected = param1.index;
      }
      
      protected function onReputationIndexChange(param1:ListEvent) : void
      {
         if(param1.index != -1)
         {
            this._lastSelected = param1.index;
         }
         this.filterQuests();
      }
      
      protected function filterQuests() : void
      {
         this._quests.sortOn("faction_id",Array.NUMERIC);
         var _loc1_:int = this._lastSelected + 1;
         var _loc2_:Array = [];
         var _loc3_:uint = 0;
         while(_loc3_ < this._quests.length)
         {
            if(this._quests[_loc3_].faction_id == _loc1_ || _loc1_ == 0)
            {
               _loc2_.push(this._quests[_loc3_]);
            }
            _loc3_++;
         }
         this.questsContent.scrollList.dataProvider = new DataProvider(_loc2_);
      }
      
      protected function filterExternal(param1:ListEvent) : void
      {
         var _loc2_:ScrollingList = null;
         if(param1.itemData)
         {
            _loc2_ = this.questsContent.scrollListReputations as ScrollingList;
            _loc2_.selectedIndex = param1.itemData.faction_id - 1;
            dispatchEvent(new Event(Event.CONNECT,true));
            this.checkReskin();
         }
      }
      
      public function register_inventory(param1:InventoryList) : void
      {
         this._inventory = param1;
      }
      
      public function addQuest(param1:Object) : void
      {
         var _loc2_:String = "";
         this.fillRewardItems(param1);
         param1.start_time = getTime();
         if(param1.proposal == false || param1.proposal == undefined && param1.status == 0)
         {
            this._quests.push(param1);
         }
         else
         {
            this._proposalQuests.push(param1);
         }
         if(this._external_renderer)
         {
            this._external_renderer.data = this._quests;
         }
         this.filterQuests();
      }
      
      public function clearQuests() : void
      {
         this._quests.length = 0;
         this._proposalQuests.length = 0;
         this.questsContent.scrollList.dataProvider = new DataProvider(this._quests);
         if(this._external_renderer)
         {
            this._external_renderer.data = this._quests;
         }
      }
      
      public function removeQuest(param1:uint) : void
      {
         var _loc2_:uint = 0;
         while(_loc2_ < this._quests.length)
         {
            if(this._quests[_loc2_].id == param1)
            {
               this._quests.splice(_loc2_,1);
               break;
            }
            _loc2_++;
         }
         if(this._external_renderer)
         {
            this._external_renderer.data = this._quests;
         }
         this.filterQuests();
      }
      
      public function updateQuest(param1:Object) : void
      {
         this.fillRewardItems(param1);
         var _loc2_:uint = 0;
         while(_loc2_ < this._quests.length)
         {
            if(this._quests[_loc2_].id == param1.id)
            {
               this._quests[_loc2_] = param1;
               param1.start_time = getTime();
               break;
            }
            _loc2_++;
         }
         this.filterQuests();
      }
      
      public function register_external_renderer(param1:IDataRenderer) : void
      {
         this._external_renderer = param1;
         (this._external_renderer as EventDispatcher).addEventListener(ListEvent.ITEM_CLICK,this.filterExternal,true);
      }
      
      public function setFactionProgress(param1:Array) : void
      {
         if(param1)
         {
            param1.length = 4;
         }
         this.questsContent.scrollListReputations.dataProvider = new DataProvider(param1);
         this.questsContent.scrollListReputations.validateNow();
         this.resetFilter(null);
      }
      
      public function fillRewardItems(param1:Object) : void
      {
         var _loc2_:uint = 0;
         var _loc3_:Object = null;
         if(param1.reward)
         {
            _loc2_ = 0;
            while(_loc2_ < param1.reward.length)
            {
               if(param1.reward[_loc2_].type == 3)
               {
                  _loc3_ = this._inventory.getItemData(param1.reward[_loc2_].param);
                  param1.reward[_loc2_].item_name = _loc3_.name;
               }
               _loc2_++;
            }
         }
      }
      
      protected function onTabIndexChange(param1:IndexEvent) : void
      {
         this.questsContent.visible = param1.index == 0;
         this.videoContent.visible = param1.index == 1;
      }
      
      protected function onAddQuestClick(param1:Event) : void
      {
         var _loc2_:Object = {
            "text":this.dummy.textField.text,
            "quest_label":this.dummy.labelTextField.text,
            "experience":100,
            "reward":this.dummy.rewardTextField.text,
            "tasks":[{
               "text":this.dummy.taskTextField.text,
               "hint":this.dummy.hintTextField.text
            }],
            "info":this.dummy.infoTextField.text,
            "time_limit":this.dummy.timeTextField.text,
            "status":1
         };
         this._quests.push(_loc2_);
         this.questsContent.scrollList.dataProvider = new DataProvider(this._quests);
      }
   }
}

