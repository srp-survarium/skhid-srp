package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.TimerEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ListItemRenderer;
   import scaleform.clik.controls.ScrollBar;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import survarium.Util;
   import survarium.data.LocalizationData;
   
   public class QuestItemRenderer extends ListItemRenderer
   {
      
      protected static var _statusColors:Array = [16773031,11790999,16724736,16777215,16777215];
      
      public var labelTextField:TextField;
      
      public var rewardTextField:TextField;
      
      public var btnReplace:Button;
      
      public var rewardBar:ButtonBar;
      
      public var taskList:ButtonBar;
      
      public var taskItem:ListItemRenderer;
      
      public var taskTextField:TextField;
      
      public var infoTextField:TextField;
      
      public var timeTextField:TextField;
      
      public var btnHint:Button;
      
      public var btnAccept:Button;
      
      public var icon:MovieClip;
      
      public var quest_icon:MovieClip;
      
      public var rewardField:TextField;
      
      public var idTextField:TextField;
      
      public var scrollBar:ScrollBar;
      
      public var quest_status_container:MovieClip;
      
      protected var _start_time:int = 0;
      
      protected var _scrollContent:ScrollContent;
      
      protected var tasksContainer:Sprite = new Sprite();
      
      public function QuestItemRenderer()
      {
         super();
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         if(_data)
         {
            this._start_time = param1.start_time;
         }
         invalidateData();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         constraintsDisabled = true;
         mouseChildren = true;
         this.icon.mouseEnabled = this.rewardField.mouseEnabled = this.labelTextField.mouseEnabled = textField.mouseEnabled = false;
         if(this.timeTextField)
         {
            this.timeTextField.mouseEnabled = false;
         }
         this.icon.visible = false;
         this.icon.gotoAndStop(2);
         if(this.btnReplace)
         {
            this.btnReplace.addEventListener(ButtonEvent.CLICK,this.callForQuestChange);
         }
         if(this.timeTextField)
         {
            QuestWindow.getTimerInstance().addEventListener(TimerEvent.TIMER,this.timerStep,false,0,true);
         }
         else if(this.quest_status_container)
         {
            this._scrollContent = new ScrollContent();
            this._scrollContent.x = int(this.labelTextField.x);
            this._scrollContent.y = int(this.labelTextField.y);
            textField.autoSize = TextFieldAutoSize.LEFT;
            addChild(this._scrollContent);
            this.labelTextField.x = 0;
            this.labelTextField.y = 0;
            textField.x = 0;
            textField.y = int(this.labelTextField.height - 3);
            this.taskList.x = 0;
            this._scrollContent.width = 435;
            this._scrollContent.height = 145;
            this._scrollContent.addContent(this.labelTextField);
            this._scrollContent.addContent(textField);
            this._scrollContent.addContent(this.taskList);
            this.scrollBar.visible = false;
            this.scrollBar.alpha = 0;
         }
      }
      
      protected function callForQuestChange(param1:ButtonEvent) : void
      {
         trace("callForQuestChange",_data.id,_data.dict_id);
         dispatchEvent(new Event(Event.CONNECT,true));
      }
      
      protected function timerStep(param1:Event = null) : void
      {
         var _loc2_:int = 0;
         if(Boolean(enabled) && Boolean(_data) && Boolean(_data.time_limit))
         {
            if(this.timeTextField)
            {
               _loc2_ = Math.max(0,_data.time_limit - (QuestWindow.getTime() - this._start_time));
               this.timeTextField.text = Util.getTimeString(_loc2_);
            }
         }
      }
      
      protected function updateFactionIcon(param1:Sprite) : void
      {
         if(this.icon.numChildren)
         {
            if(Boolean(param1) && this.icon.contains(param1))
            {
               return;
            }
            this.icon.removeChildAt(0);
         }
         if(param1)
         {
            this.icon.addChild(param1);
         }
      }
      
      override protected function updateText() : void
      {
         mouseChildren = true;
         if(_data)
         {
            if(this.btnReplace)
            {
               this.btnReplace.enabled = _data.proposal == false || _data.proposal == undefined && _data.status == 0;
               this.btnReplace.visible = this.btnReplace.enabled;
               this.btnReplace.label = LocalizationData.getName("change_quest");
            }
            _data.name = _data.quest_label;
            this.rewardBar.spacing = 20;
            this.icon.visible = true;
            this.taskList.height = 80;
            if(this.labelTextField)
            {
               this.labelTextField.text = _data.quest_label;
            }
            textField.text = _data.text;
            this.rewardField.text = LocalizationData.getName("reward");
            this.timerStep();
            if(textField.maxScrollV < 2)
            {
               this.taskList.y = int(textField.y + textField.textHeight + 6);
            }
            else
            {
               this.taskList.y = int(textField.y + textField.height + 6);
            }
            this.taskList.dataProvider = new DataProvider(_data.tasks);
            this.taskList.dataProvider.invalidate();
            this.updateFactionIcon(_data.faction_icon);
            this.idTextField.text = _data.dict_id != undefined ? _data.dict_id : "";
            if(this.quest_icon)
            {
               this.quest_icon.gotoAndStop(_data.quest_icon + 1);
            }
            if(Boolean(this.quest_icon) && Boolean(this.quest_icon.icon_back))
            {
               this.quest_icon.icon_back.gotoAndStop(_data.faction_id);
            }
            if(_data.reward)
            {
               this.rewardBar.dataProvider = new DataProvider(_data.reward);
               this.rewardBar.validateNow();
            }
            if(Boolean(this.quest_status_container) && _data.status != undefined)
            {
               this.quest_status_container.visible = true;
               this.quest_status_container.textField.alpha = 0.8;
               this.quest_status_container.textField.text = LocalizationData.getName(String("quest_status_" + _data.status));
               if(this.timeTextField)
               {
                  this.timeTextField.visible = false;
               }
            }
            else if(this.quest_status_container)
            {
               if(this.timeTextField)
               {
                  this.timeTextField.visible = true;
               }
               this.quest_status_container.visible = false;
            }
         }
         else
         {
            if(this.quest_icon)
            {
               this.quest_icon.gotoAndStop(1);
               this.quest_icon.visible = false;
            }
            if(this.quest_status_container)
            {
               this.quest_status_container.visible = false;
            }
            this.icon.visible = false;
            this.labelTextField.text = "";
            textField.text = "";
            if(this.btnReplace)
            {
               this.btnReplace.visible = false;
            }
            this.rewardField.text = "";
            if(this.timeTextField)
            {
               this.timeTextField.text = "";
            }
            this.idTextField.text = "";
            this.updateFactionIcon(null);
         }
         if(this.scrollBar)
         {
            this.scrollBar.visible = false;
            this.scrollBar.alpha = 0;
         }
      }
   }
}

