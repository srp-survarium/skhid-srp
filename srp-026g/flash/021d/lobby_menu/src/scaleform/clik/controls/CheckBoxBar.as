package scaleform.clik.controls
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.InputEvent;
   
   public class CheckBoxBar extends ButtonBar
   {
      
      protected var _selected:Array = new Array();
      
      protected var _changed:Boolean = false;
      
      public function CheckBoxBar()
      {
         super();
      }
      
      public function getSelectedIndexes() : Array
      {
         var _loc2_:Button = null;
         this._selected.length = 0;
         var _loc1_:uint = 0;
         while(_loc1_ < _renderers.length)
         {
            _loc2_ = _renderers[_loc1_] as Button;
            if(_loc2_.selected == true)
            {
               this._selected.push(_loc1_ + 1);
            }
            _loc1_++;
         }
         return this._selected;
      }
      
      override protected function configUI() : void
      {
         tabEnabled = _focusable && enabled;
         if(_group == null)
         {
            _group = new ButtonGroup(name + "Group",this);
            _group.multiselect = true;
         }
         _group.addEventListener(ButtonEvent.CLICK,this.handleButtonGroupChange,false,0,true);
         if(container == null)
         {
            container = new MovieClip();
            addChild(container);
         }
         addEventListener(InputEvent.INPUT,handleInput,false,0,true);
      }
      
      override protected function populateRendererData(param1:Button, param2:uint) : void
      {
         param1.label = itemToLabel(_dataProvider.requestItemAt(param2));
         param1.data = _dataProvider.requestItemAt(param2);
         param1.selected = param1.data.selected;
      }
      
      override protected function setupRenderer(param1:Button, param2:uint) : void
      {
         param1.owner = this;
         param1.focusable = false;
         param1.focusTarget = this;
         param1.toggle = true;
         param1.allowDeselect = true;
         param1.selected = true;
      }
      
      override public function set selectedIndex(param1:int) : void
      {
         var _loc4_:Button = null;
         var _loc2_:uint = 0;
         while(_loc2_ < _renderers.length)
         {
            _loc4_ = _renderers[_loc2_] as Button;
            _loc4_.displayFocus = false;
            _loc4_.validateNow();
            _loc2_++;
         }
         var _loc3_:int = _selectedIndex;
         _loc4_ = _renderers[_loc3_] as Button;
         _selectedIndex = param1;
         _loc4_ = _renderers[_selectedIndex] as Button;
         if(_loc4_)
         {
            _loc4_.displayFocus = false;
            _loc4_.validateNow();
         }
         if(this._changed)
         {
            dispatchEvent(new IndexEvent(IndexEvent.INDEX_CHANGE,true,true,_selectedIndex,_loc3_,_dataProvider[_selectedIndex]));
            this._changed = false;
         }
      }
      
      override protected function handleButtonGroupChange(param1:Event) : void
      {
         this._changed = true;
         this.selectedIndex = _group.selectedIndex;
      }
   }
}

